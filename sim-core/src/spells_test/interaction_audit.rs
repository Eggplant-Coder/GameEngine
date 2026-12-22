//! Single-world checks via queued inputs, live projectiles and injected contacts.
//! Fault injection tests only the error boundary. Rollback is outside P0.
use super::*;
use crate::spellbook::{MarkKind, SpellKey};

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

fn encounter(order: [usize; 3], shield_tick: u32) -> World {
    let mut cfg = Config::fixture(27);
    cfg.roster[0] = Champion::Darius;
    cfg.roster[1] = Champion::Morgana;
    let mut w = game_with_config(cfg);
    let b = at_pos(&mut w, 8, 0., 0.);
    let a = at_pos(&mut w, 0, 180., 0.);
    at_pos(&mut w, 1, 375., 0.);
    let commands = [
        (0, 0, CommandKind::Attack(b)),
        (
            8,
            0,
            CommandKind::Cast {
                slot: Slot::Q,
                point: Point::new(1000., 0.),
                target: None,
            },
        ),
        (
            1,
            shield_tick,
            CommandKind::Cast {
                slot: Slot::E,
                point: w.s.units[a].pos,
                target: Some(a),
            },
        ),
    ];
    let inputs = order.map(|i| {
        let (seat, tick, kind) = commands[i];
        (
            w.seat(seat).unwrap(),
            Command {
                route: w.route(),
                seat,
                tick,
                seq: 1,
                kind,
            },
        )
    });
    w.submit_batch(&inputs).unwrap();
    let (permit, command) = inputs[0];
    assert_eq!(w.submit(permit, command), Err(Reject::Duplicate));
    w
}

#[test]
fn three_actors_replay_across_submissions_storage_and_restore() {
    let mut expected = None;
    for order in ORDERS {
        for restore in [false, true] {
            let mut w = encounter(order, 0);
            let (a, b, c) = (w.actor(0), w.actor(8), w.actor(1));
            let mut timeline = Vec::new();
            for tick in 0..29 {
                if restore && tick == ms(250) + 1 {
                    assert!(!w.s.magic.flights.is_empty());
                    let snapshot = w.snapshot().unwrap();
                    w = World::restore(w.route(), &snapshot).unwrap();
                    w.s.units.reverse_rows();
                    w.rebuild_index();
                }
                go(&mut w, 1);
                if !w.trace().is_empty() {
                    timeline.push((tick, w.trace().to_vec()));
                }
            }
            if expected.is_none() {
                println!("contacts {timeline:?}");
            }
            assert_eq!(w.s.units[a].hp, 5000.);
            assert_eq!(w.s.units[a].root, 0);
            assert!(w.s.units[b].hp < 5000.);
            let mark = w.mark_index(a, b, MarkKind::Bleed).unwrap();
            assert_eq!(w.s.effects.marks_on(b)[mark].stacks, 1);
            assert!(w.s.units[c].hp < 5000. && w.s.units[c].root > w.tick());
            let result = (w.hash(), timeline);
            assert_eq!(expected.get_or_insert_with(|| result.clone()), &result);
        }
    }
}

#[test]
fn shield_on_contact_tick_and_next_tick() {
    let contact = {
        let mut w = encounter(ORDERS[0], 0);
        (0..29)
            .find(|_| {
                go(&mut w, 1);
                w.trace()
                    .iter()
                    .any(|e| e.source == w.actor(8) && e.target == w.actor(0))
            })
            .unwrap()
    };
    for delay in [0, 1] {
        let mut w = encounter(ORDERS[0], contact + delay);
        let a = w.actor(0);
        go(&mut w, contact + 2);
        let u = &w.s.units[a];
        println!(
            "contact {contact}, delay {delay}, hp {}, shield {}, root {}",
            u.hp, u.magic_shield, u.root
        );
        assert_eq!(u.hp == 5000., delay == 0);
        assert_eq!(u.root > w.tick(), delay == 1);
    }
}

#[test]
fn crossing_shield_and_damage_projectiles() {
    // Align Q at 25% of tick 26 and W at 12.5% or 75% of the same tick.
    // The target remains stationary. Read actual projectile geometry before the step.
    for distance in [580., 585., 605.] {
        let mut cfg = Config::fixture(27);
        cfg.roster[3] = Champion::Lux;
        let mut w = game_with_config(cfg);
        let v = at_pos(&mut w, 0, 0., 0.);
        let q = at_pos(&mut w, 8, -340., 0.);
        let shield = at_pos(&mut w, 3, 0., -distance);
        aim(&mut w, 8, Slot::Q, 600., 0.);
        aim(&mut w, 3, Slot::W, 0., 480.);
        go(&mut w, ms(250) + 1 + 5);
        let contact = |owner| {
            let p = w.s.shots.iter().find(|s| s.owner == owner).unwrap();
            let u = &w.s.units[v];
            let start = p.pos - u.pos;
            let f =
                crate::combat::contact(start, start + p.dir * (p.speed * DT), p.radius + u.radius)
                    .unwrap();
            (f * 1e6).round() as u32
        };
        let (q_at, shield_at) = (contact(q), contact(shield));
        assert_eq!(shield_at < q_at, distance == 580.);
        assert_eq!(w.s.units[v].shield, 0.);
        go(&mut w, 1);
        let hit = w.trace().iter().find(|e| e.target == v).unwrap();
        assert_eq!(hit.when, q_at);
        assert_eq!(hit.absorbed, if shield_at <= q_at { 40. } else { 0. });
        assert_eq!(hit.loss + hit.absorbed, 80.);
        assert_eq!(hit.absorbed + w.s.units[v].shield, 40.);
        println!(
            "Q at {q_at}, W at {shield_at}, lost {}, absorbed {}",
            hit.loss, hit.absorbed
        );
    }
}

#[test]
fn overlapping_roots_preserve_longer_control() {
    let mut cfg = Config::fixture(27);
    cfg.roster[0] = Champion::Lux;
    let mut w = game_with_config(cfg);
    at_pos(&mut w, 0, 0., 0.);
    at_pos(&mut w, 4, 350., -560.);
    let v = at_pos(&mut w, 5, 350., 0.);
    aim(&mut w, 0, Slot::Q, 1100., 0.);
    go(&mut w, ms(530));
    let original = w.s.units[v].root;
    assert!(original > w.tick() + sec(1));
    aim(&mut w, 4, Slot::E, 350., 330.);
    go(&mut w, ms(770));
    assert!(w.s.units[v].root > w.tick());
    assert!(w.s.heroes[4].runtime.dash.is_some());
    assert_eq!(w.s.units[v].root, original);
    println!(
        "Lux Q root until {original}, after Leona E until {}",
        w.s.units[v].root
    );
}

#[test]
fn tied_contacts_with_one_block() {
    // Synthetic input to settle. An exact tie on the current sort fields
    // should consume only one block. Report which status made it through.
    for reverse in [false, true] {
        let mut w = game();
        let (actor, victim) = (w.actor(8), w.actor(0));
        let mut stun = Impact::spell(actor, victim, 100., DamageType::Magic);
        let mut silence = stun;
        stun.stun = sec(1);
        silence.silence = sec(1);
        let mut hits = vec![stun, silence];
        if reverse {
            hits.reverse()
        }
        w.s.units[victim].block_until = sec(1);
        w.settle(hits).unwrap();
        let u = &w.s.units[victim];
        println!(
            "reverse {reverse}, stun {}, silence {}",
            u.stunned, u.silence
        );
        assert_eq!(w.trace().iter().filter(|e| e.blocked).count(), 1);
        assert_eq!(u.hp, 4900.);
        assert_eq!((u.stunned, u.silence), (0, sec(1)));
    }
}

#[test]
fn one_second_silence_on_cast_boundary() {
    let mut w = game();
    go(&mut w, 100);
    let v = w.actor(0);
    let mut hit = Impact::spell(w.actor(8), v, 10., DamageType::Magic);
    hit.silence = sec(1);
    w.settle(vec![hit]).unwrap();
    let end = 100 + sec(1);
    assert_eq!(w.s.units[v].silence, end);
    for (seq, tick) in [(1, end - 1), (2, end)] {
        let command = Command {
            route: w.route(),
            seat: 0,
            tick,
            seq,
            kind: CommandKind::Cast {
                slot: Slot::W,
                point: Point::ZERO,
                target: None,
            },
        };
        w.submit(w.seat(0).unwrap(), command).unwrap();
    }
    go(&mut w, sec(1) + 1);
    let outcomes: Vec<_> = w
        .observe(0)
        .unwrap()
        .events
        .into_iter()
        .filter(|e| e.source == Some(v) && e.seq.is_some())
        .map(|e| (e.tick, e.kind))
        .collect();
    assert_eq!(
        outcomes,
        [
            (end - 1, EventKind::Rejected(Reject::Disabled)),
            (end, EventKind::Applied)
        ]
    );
}

#[test]
fn two_lethal_contacts_credit_one_death_and_one_kill() {
    let mut expected = None;
    for reverse in [false, true] {
        let mut w = game();
        let v = w.actor(0);
        w.s.units[v].hp = 60.;
        let mut hits = [5, 8].map(|seat| Impact::spell(w.actor(seat), v, 100., DamageType::Magic));
        if reverse {
            hits.reverse();
        }
        w.settle(hits.to_vec()).unwrap();
        assert_eq!(w.trace().len(), 2);
        assert_eq!(w.trace().iter().filter(|e| e.lethal).count(), 1);
        assert_eq!(w.trace().iter().map(|e| e.loss).sum::<f64>(), 60.);
        assert_eq!(w.s.heroes[0].deaths, 1);
        assert_eq!(w.s.heroes[5].kills + w.s.heroes[8].kills, 1);
        assert_eq!(*expected.get_or_insert_with(|| w.hash()), w.hash());
    }
}

#[test]
fn bleed_and_item_refresh_keep_cadence_and_respect_life() {
    let mut cfg = Config::fixture(27);
    cfg.roster[5] = Champion::Darius;
    let mut w = game_with_config(cfg);
    let (a, b, v) = (w.actor(5), w.actor(6), w.actor(0));
    w.s.heroes[5].items[0] = 6653;
    w.refresh_stats(5);
    let mut q = Impact::spell(a, v, 100., DamageType::Physical);
    q.skill = Some(SpellKey {
        champion: Champion::Darius,
        slot: Slot::Q,
        rank: 1,
    });
    w.settle(vec![q, Impact::basic(b, v, 10.)]).unwrap();
    let bleed = |w: &World, owner| {
        w.s.effects.marks_on(v)[w.mark_index(owner, v, MarkKind::Bleed).unwrap()]
    };
    let first = bleed(&w, a);
    assert_eq!(w.s.effects.periodic.len(), 1);
    go(&mut w, 12);
    w.settle(vec![q]).unwrap();
    let refreshed = bleed(&w, a);
    assert_eq!((refreshed.stacks, bleed(&w, b).stacks), (2, 1));
    assert_eq!(refreshed.until, first.until + 12);
    assert_eq!(
        refreshed.pulses.unwrap().next(),
        first.pulses.unwrap().next()
    );
    assert_eq!(refreshed.amount, 2. * first.amount);
    assert_eq!(w.s.effects.periodic.len(), 1);
    let mut pulses = Vec::new();
    while w.tick() <= first.pulses.unwrap().next() {
        let t = w.tick();
        go(&mut w, 1);
        for e in w.trace().iter().filter(|e| e.target == v) {
            pulses.push((t, e.source, e.loss));
        }
    }
    println!(
        "first bleed {}, refreshed until {}, pulses {pulses:?}",
        first.pulses.unwrap().next(),
        refreshed.until
    );
    let amounts = |t, owner| {
        pulses
            .iter()
            .filter(|e| e.0 == t && e.1 == owner)
            .map(|e| e.2)
            .collect::<Vec<_>>()
    };
    assert_eq!(pulses.len(), 4);
    assert_eq!(amounts(ms(500), a), [50.]);
    assert_eq!(amounts(sec(1), a), [50.]);
    assert_eq!(amounts(first.pulses.unwrap().next(), a), [refreshed.amount]);
    assert_eq!(
        amounts(first.pulses.unwrap().next(), b),
        [bleed(&w, b).amount]
    );
    w.s.units[v].life += 1;
    assert!(w.mark_index(a, v, MarkKind::Bleed).is_none());
    go(&mut w, 1);
    assert!(w.s.effects.periodic.is_empty() && w.s.effects.marks.is_empty());
}

#[test]
fn passive_consumption_and_trace_scope() {
    let mut w = game();
    let a = at_pos(&mut w, 8, 0., 0.);
    let v = at_pos(&mut w, 0, 350., 0.);
    aim(&mut w, 8, Slot::Q, 1000., 0.);
    go(&mut w, 45);
    assert!(w.mark_index(a, v, MarkKind::Illumination).is_some());
    basic(&mut w, a, v);
    assert!(w.mark_index(a, v, MarkKind::Illumination).is_none());
    assert_eq!(w.trace().len(), 2);
    assert_eq!(
        w.trace().iter().map(|e| e.loss).collect::<Vec<_>>(),
        [10., 130.]
    );
    assert_eq!(w.trace()[1].event_id, w.trace()[0].event_id + 1);
    let hp = w.s.units[v].hp;
    basic(&mut w, a, v);
    assert_eq!(hp - w.s.units[v].hp, 10.);
}

#[test]
fn same_contact_repeat_scopes() {
    for (casts, count) in [
        ([None, None], 2),
        ([Some(1), Some(1)], 1),
        ([Some(1), Some(2)], 2),
    ] {
        let mut w = game();
        let (a, v) = (w.actor(8), w.actor(0));
        for once_per_cast in casts {
            let mut h = Impact::spell(a, v, 100., DamageType::Magic);
            h.window = once_per_cast.map(hit_history::Window::cast);
            w.settle(vec![h]).unwrap();
        }
        assert_eq!(w.trace().len(), count);
        assert_eq!(5000. - w.s.units[v].hp, 100. * count as f64);
    }
}

#[test]
fn late_group_failure_probe() {
    // Fault injection inside the engine. A legal client cannot send Impact.
    let mut w = game();
    let (a, v) = (w.actor(8), w.actor(0));
    let h = Impact::spell(a, v, 100., DamageType::Magic);
    let mut invalid = h;
    invalid.at = 1;
    invalid.tag = crate::combat::AttackTag::Obelisk;
    invalid.damage = f64::INFINITY;
    w.s.magic.immediate.extend([h, invalid]);
    let before = w.hash();
    assert_eq!(w.step_ticks(1), Err(Reject::InvalidConfig));
    assert_eq!(w.tick(), 0);
    println!(
        "state changed after failed tick {}, hp {}, pending immediate {}",
        w.hash() != before,
        w.s.units[v].hp,
        w.s.magic.immediate.len()
    );
}

#[test]
fn overlapping_sources_clear_and_expire_independently() {
    let mut w = game();
    let (a, b, v) = (w.actor(5), w.actor(6), w.actor(0));
    let mut hit = Impact::spell(a, v, 1., DamageType::Magic);
    hit.stun = 30;
    let mut other = hit;
    other.owner = b;
    other.stun = 10;
    other.silence = 20;
    w.settle(vec![hit, other]).unwrap();
    assert_eq!(w.s.units[v].stunned, 30);
    w.s.effects
        .clear(v, &mut w.s.units[v], Status::Stun, Some(a), w.s.tick);
    assert_eq!(w.s.units[v].stunned, 10);
    go(&mut w, 11);
    assert_eq!((w.s.units[v].stunned, w.s.units[v].silence), (0, 20));
    w.s.units[v].life += 1;
    go(&mut w, 1);
    assert_eq!(w.s.units[v].silence, 0);
}

#[test]
fn shield_capacity_expiry_and_slow_fallback() {
    let mut w = game();
    let (a, b, v) = (w.actor(1), w.actor(2), w.actor(0));
    let u = &mut w.s.units[v];
    for (caster, end, amount, slow) in [(a, 30, 80., 0.2), (b, 10, 40., 0.6)] {
        w.s.effects
            .apply(v, u, caster, 0, Status::Shield, end, amount);
        w.s.effects
            .slow(v, u, caster, 0, slow, end, SlowCurve::Constant);
    }
    assert_eq!((u.shield, u.slow), (120., 0.6));
    w.settle(vec![Impact::spell(w.actor(8), v, 15., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.s.units[v].shield, 105.);
    go(&mut w, 11);
    assert_eq!((w.s.units[v].shield, w.s.units[v].slow), (80., 0.2));
    go(&mut w, 20);
    assert_eq!((w.s.units[v].shield, w.s.units[v].slow), (0., 0.));
}

#[test]
fn damage_ids_survive_reflection_pulses_and_restore() {
    let mut w = game();
    let (a, v) = (w.actor(8), w.actor(0));
    w.s.units[v].reflect = 0.5;
    basic(&mut w, a, v);
    let ids = |w: &World| w.trace().iter().map(|e| e.event_id).collect::<Vec<_>>();
    assert_eq!(ids(&w), [1, 2]);
    w.s.units[v].reflect = 0.;
    w.pulse(
        a,
        v,
        crate::periodic::Effect::Torment(crate::catalog::School::Magic),
        20.,
        [0.5, 0.5, 1.],
    );
    let snap = w.snapshot().unwrap();
    let mut hashes = Vec::new();
    for restore in [false, true] {
        if restore {
            w = World::restore(w.route(), &snap).unwrap();
        }
        go(&mut w, ms(500) + 1);
        assert_eq!(ids(&w), [3]);
        go(&mut w, sec(1) - ms(500));
        assert_eq!(ids(&w), [4]);
        hashes.push(w.hash());
    }
    assert_eq!(hashes[0], hashes[1]);
    drop(w);
    assert_eq!(game().s.damage_serial, 0);
}

#[test]
fn hit_key_covers_owner_effect_pass_and_life() {
    use crate::hit_history::Window;
    let mut w = game();
    let (a, b, v) = (w.actor(5), w.actor(8), w.actor(0));
    for (source, effect, pass) in [(a, 0, 0), (a, 0, 1), (a, 1, 0), (b, 0, 0)] {
        let mut hit = Impact::spell(source, v, 5., DamageType::Magic);
        hit.window = Some(Window::Cast {
            id: 42,
            effect,
            pass,
        });
        w.settle(vec![hit, hit]).unwrap();
        w.settle(vec![hit]).unwrap();
    }
    assert_eq!(w.trace().len(), 4);
    assert_eq!(w.s.units[v].hp, 4980.);
}

#[test]
fn pull_targets_are_independent_of_dense_storage_order() {
    let mut baseline = None;
    for reverse in [false, true] {
        let mut w = game();
        at_pos(&mut w, 6, 0., 0.);
        let a = at_pos(&mut w, 0, 250., 35.);
        let b = at_pos(&mut w, 1, 410., -30.);
        if reverse {
            w.s.units.reverse_rows();
            w.rebuild_index();
        }
        aim(&mut w, 6, Slot::E, 600., 0.);
        go(&mut w, 20);
        assert!(w.s.units[a].slow_until > w.tick() && w.s.units[b].slow_until > w.tick());
        assert_eq!(*baseline.get_or_insert_with(|| w.hash()), w.hash());
    }
}
