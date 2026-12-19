use crate::{resolution::*, *};
use std::collections::BTreeMap;
fn id(i: u32) -> EntityId {
    EntityId {
        slot: i,
        generation: 1,
    }
}
fn victim(hp: f64) -> Health {
    Health::new(hp)
}
fn damage(order: u32, from: u32, to: u32, n: f64) -> Proposal {
    Proposal::hit(100, order as u64, id(from), id(to), n)
}
#[test]
fn i01_shared_absorption_in_96_orders() {
    let mut tried = 0;
    for (time, block, hp, amount, over, kill) in [
        (100, false, 10., 100., 0., None),
        (99, false, 10., 100., 0., None),
        (101, false, 0., 0., 90., Some(id(2))),
        (100, true, 0., 80., 10., Some(id(3))),
    ] {
        let input = [
            damage(10, 1, 5, 80.),
            damage(20, 2, 5, 60.),
            damage(30, 3, 5, 50.),
            Proposal::grant(time, 40, id(4), id(5), 100., block),
        ];
        let mut baseline = None;
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    if a == b || b == c || a == c {
                        continue;
                    }
                    let d = 6 - a - b - c;
                    let state = Ledger::new([(id(5), victim(100.))]);
                    let r = resolve(
                        &state,
                        &[input[a], input[b], input[c], input[d]],
                        Limits::default(),
                    )
                    .unwrap();
                    assert_eq!(r.ledger.health[&id(5)].hp, hp);
                    assert_eq!(r.entries.iter().map(|e| e.absorbed).sum::<f64>(), amount);
                    assert_eq!(r.entries.iter().map(|e| e.overkill).sum::<f64>(), over);
                    assert_eq!(r.entries.iter().find(|e| e.lethal).map(|e| e.source), kill);
                    assert_eq!(
                        r.entries.iter().filter(|e| e.lethal).count(),
                        usize::from(kill.is_some())
                    );
                    if let Some(ref prev) = baseline {
                        assert_eq!(prev, &r);
                    }
                    baseline = Some(r);
                    tried += 1;
                }
            }
        }
    }
    assert_eq!(tried, 96)
}
#[test]
fn i02_collision_does_not_imply_damage() {
    let wall = Capabilities::BARRIER;
    assert!(
        wall.collision() && !wall.damage() && !wall.target() && !wall.control() && !wall.on_hit()
    );
    let immune = Capabilities::BODY.without(Capabilities::CC);
    assert!(immune.damage() && !immune.control());
    let candidates = [
        Contact {
            when: 72,
            id: id(3),
            caps: immune,
        },
        Contact {
            when: 9,
            id: id(1),
            caps: wall,
        },
        Contact {
            when: 40,
            id: id(2),
            caps: Capabilities::BODY,
        },
    ];
    let mut reverse = candidates;
    reverse.reverse();
    for c in [candidates, reverse] {
        assert!(pierce(c, 2).is_empty());
        assert_eq!(
            pierce(c.into_iter().filter(|v| v.id != id(1)), 2),
            vec![id(2), id(3)]
        );
        assert_eq!(
            pierce(c.into_iter().filter(|v| v.id != id(1)), 1),
            vec![id(2)]
        );
    }
}
#[test]
fn i03_atomic_split() {
    assert_eq!(
        split(101, &[(1, id(3)), (0, id(2)), (3, id(1))]).unwrap(),
        [(id(2), 34), (id(3), 34), (id(1), 33)]
    );
    assert_eq!(
        split(101, &[(1, id(3)), (0, id(2))]).unwrap(),
        [(id(2), 51), (id(3), 50)]
    );
    assert!(split(101, &[(1, id(1)), (2, id(1))]).is_err());
    for n in 1..80 {
        let group: Vec<_> = (0..n).map(|i| (i, id(i))).collect();
        for amount in [0, 1, 5, 80, 195, 99999] {
            assert_eq!(
                split(amount, &group)
                    .unwrap()
                    .iter()
                    .map(|v| v.1)
                    .sum::<u32>(),
                amount
            )
        }
    }
}
#[test]
fn i04_cross_actor_shield() {
    let mut h = victim(100.);
    h.shared = Some(81);
    let mut s = Ledger::new([(id(10), h), (id(11), h)]);
    s.resources = BTreeMap::from([(81, 100.)]);
    let pair = [damage(1, 1, 10, 70.), damage(2, 2, 11, 70.)];
    let a = resolve(&s, &pair, Limits::default()).unwrap();
    assert_eq!(a.ledger.resources[&81], 0.);
    assert_eq!(a.ledger.health[&id(10)].hp, 100.);
    assert_eq!(a.ledger.health[&id(11)].hp, 60.);
    assert_eq!(
        a,
        resolve(&s, &[pair[1], pair[0]], Limits::default()).unwrap()
    );
}
#[test]
fn i05_reflection_and_atomic_overflow() {
    let mut def = victim(100.);
    def.reflect = 0.5;
    let mut atk = def;
    atk.hp = 50.;
    let s = Ledger::new([(id(1), atk), (id(2), def)]);
    let mut p = damage(2, 1, 2, 40.);
    p.vamp = 0.25;
    let r = resolve(&s, &[p], Limits::default()).unwrap();
    assert_eq!(r.ledger.health[&id(1)].hp, 40.);
    assert_eq!(r.ledger.health[&id(2)].hp, 60.);
    assert_eq!(r.entries.len(), 2);
    assert_eq!(r.entries[1].parent, Some(2));
    assert!(matches!(
        resolve(
            &s,
            &[p],
            Limits {
                max_events: 1,
                max_depth: 8
            }
        ),
        Err(Fault::Budget { root: 2, .. })
    ));
    assert!(matches!(
        resolve(
            &s,
            &[p],
            Limits {
                max_events: 10,
                max_depth: 0
            }
        ),
        Err(Fault::Budget { root: 2, .. })
    ));
    assert_eq!(s.health[&id(1)].hp, 50.);
}
#[test]
fn i06_owner_is_captured_at_release() {
    let mut p = damage(9, 3, 5, 50.);
    p.credit = Some(id(1));
    let replacement = EntityId {
        slot: 3,
        generation: 2,
    };
    let s = Ledger::new([(replacement, victim(100.)), (id(5), victim(25.))]);
    let r = resolve(&s, &[p], Limits::default()).unwrap();
    assert_eq!(r.entries[0].credited, Some(id(1)));
    assert!(r.entries[0].lethal);
    assert_eq!(r.ledger.health[&replacement].hp, 100.);
}
#[test]
fn i07_mutual_kill() {
    for (left, right) in [(id(0), id(5)), (id(5), id(0))] {
        let s = Ledger::new([(left, victim(50.)), (right, victim(50.))]);
        let a = Proposal::hit(10, 3, left, right, 55.);
        let b = Proposal::hit(10, 4, right, left, 90.);
        let result = resolve(&s, &[b, a], Limits::default()).unwrap();
        assert_eq!(result.entries.iter().filter(|v| v.lethal).count(), 2);
        assert_eq!(result, resolve(&s, &[a, b], Limits::default()).unwrap());
    }
}
#[test]
fn i08_duplicate_claims_and_invalid_inputs() {
    let s = Ledger::new([(id(5), victim(80.))]);
    let p = damage(7, 1, 5, 33.);
    let mut dup = p;
    dup.key = 8;
    dup.once = Some(1);
    let mut q = p;
    q.once = Some(1);
    assert_eq!(
        resolve(&s, &[dup, q], Limits::default())
            .unwrap()
            .ledger
            .health[&id(5)]
            .hp,
        47.
    );
    let mut a = p;
    for n in [f64::INFINITY, f64::NEG_INFINITY, -1., f64::NAN] {
        a.amount = n;
        assert_eq!(resolve(&s, &[a], Limits::default()), Err(Fault::Invalid));
    }
    assert_eq!(resolve(&s, &[p, p], Limits::default()), Err(Fault::Invalid))
}
