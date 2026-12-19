//! Fixed-corpus properties exercise the public APIs and the released catalog.
use sim_core::{resolution::*, *};
fn id(slot: u32) -> EntityId {
    EntityId {
        slot,
        generation: 1,
    }
}

#[test]
fn action_matrix_and_denied_combinations() {
    use Kind::*;
    let body = [true, true, true, true, true, false];
    let fort = [true, true, true, false, false, false];
    let ward = [true, false, true, false, false, false];
    let barrier = [false, true, false, false, false, true];
    let unknown = [false; 6];
    let flags = |a: Capabilities| {
        [
            a.target(),
            a.collision(),
            a.damage(),
            a.control(),
            a.on_hit(),
            a.blocks(),
        ]
    };
    for k in [Hero, Melee, Caster, Siege, Super, Monster, Summon] {
        assert_eq!(flags(Capabilities::of(k)), body);
    }
    for k in [Turret, Inhibitor, Nexus] {
        assert_eq!(flags(Capabilities::of(k)), fort)
    }
    assert_eq!(flags(Capabilities::of(Ward)), ward);
    assert_eq!(flags(Capabilities::BARRIER), barrier);
    assert_eq!(flags(Capabilities::default()), unknown);
    assert_eq!(
        flags(Capabilities::BODY.without(Capabilities::CC)),
        [true, true, true, false, true, false]
    );
    for limit in 0..4 {
        for boundary in 1..5 {
            let mut events = Vec::new();
            for j in 1..5 {
                events.push(Contact {
                    when: j,
                    id: id(j),
                    caps: Capabilities::BODY,
                });
                events.push(Contact {
                    when: j,
                    id: id(j),
                    caps: Capabilities::BODY,
                });
                events.push(Contact {
                    when: j,
                    id: id(10 + j),
                    caps: Capabilities::of(Ward),
                });
            }
            events.push(Contact {
                when: boundary,
                id: id(21),
                caps: Capabilities::BARRIER,
            });
            let expected = (1..boundary).map(id).take(limit).collect::<Vec<_>>();
            assert_eq!(pierce(events.clone(), limit), expected);
            events.reverse();
            assert_eq!(pierce(events, limit), expected);
        }
    }
}
fn next(v: &mut u32) -> u32 {
    *v = v.wrapping_mul(1664525).wrapping_add(1013904223);
    *v
}
#[test]
fn ten_thousand_shield_and_death_cases_are_conservative() {
    let mut random = 78511;
    for seed in 0..10000 {
        let hp = (1 + next(&mut random) % 2000) as f64;
        let shield = (next(&mut random) % 714) as f64;
        let mut initial = Health::new(hp);
        initial.shield = shield;
        initial.magic_shield = (next(&mut random) % 201) as f64;
        initial.block = next(&mut random).is_multiple_of(3);
        let ledger = Ledger::new([(id(9), initial)]);
        let mut intents = vec![];
        let mut sum = 0.;
        for i in 0..6 {
            let damage = (next(&mut random) % 800) as f64;
            sum += damage;
            let mut hit = Proposal::hit(5, i as u64, id(i), id(9), damage);
            hit.magic = next(&mut random).is_multiple_of(2);
            intents.push(hit)
        }
        let result = resolve(&ledger, &intents, Limits::default()).unwrap();
        let final_state = &result.ledger.health[&id(9)];
        assert_eq!(
            hp - final_state.hp,
            result.entries.iter().map(|p| p.loss).sum::<f64>(),
            "seed {seed}"
        );
        assert_eq!(
            sum,
            result
                .entries
                .iter()
                .map(|p| p.loss + p.overkill + p.absorbed)
                .sum::<f64>()
        );
        assert_eq!(
            result.entries.iter().filter(|e| e.lethal).count(),
            usize::from(final_state.hp == 0.)
        );
        let rot = (next(&mut random) % 6) as usize;
        intents.rotate_left(rot);
        intents.reverse();
        assert_eq!(
            resolve(&ledger, &intents, Limits::default()),
            Ok(result),
            "seed {seed}"
        );
    }
}
#[test]
fn invalid_input_corpus_is_atomic() {
    let mut w = World::new(Route::new(1, 1), Config::rift(785)).unwrap();
    let base = w.hash();
    let mut random = 8883;
    let permit = w.seat(0).unwrap();
    for i in 0..4000 {
        let bad = match i % 6 {
            0 => CommandKind::Attack(id(1000 + next(&mut random) % 1000)),
            1 => CommandKind::Move(Point::new(f64::NAN, 0.)),
            2 => CommandKind::AttackMove(Point::new(0., f64::INFINITY)),
            3 => CommandKind::Smite(id(90000)),
            4 => CommandKind::Ward(Point::new(-HALF - 1., 0.)),
            _ => CommandKind::Cast {
                slot: Slot::Q,
                point: Point::new(1e30, 0.),
                target: None,
            },
        };
        let first = Command {
            route: w.route(),
            seat: 0,
            seq: 1,
            tick: w.tick(),
            kind: CommandKind::Stop,
        };
        let second = Command {
            seq: 2,
            kind: bad,
            ..first
        };
        assert!(
            w.submit_batch(&[(permit, first), (permit, second)], 0)
                .is_err()
        );
        assert_eq!(w.last_sequence(0), Ok(0))
    }
    assert_eq!(w.hash(), base)
}
