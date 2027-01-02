//! P0 single-world arbitration and damage provenance. Only projectile geometry may inspect a contact fraction.
use super::*;
use crate::state::{Payload, Shot};

fn add_basic(w: &mut World, source: u8, victim: EntityId, fraction: f64) {
    let id = w.actor(source);
    let u = &w.s.units[id];
    let speed = u.missile;
    assert!(speed > 0.);
    w.s.shots.push(Shot {
        owner: id,
        team: u.team,
        pos: w.s.units[victim].pos - Point::new(speed * DT * fraction, 0.),
        dir: Point::new(1., 0.),
        speed,
        radius: 0.,
        damage: 100.,
        left: 0.,
        kind: Payload::Basic {
            target: victim,
            life: w.s.units[victim].life,
            critical: false,
        },
    });
}

#[test]
fn t1_first_body_on_one_segment_even_when_rows_are_reversed() {
    for reverse in [false, true] {
        let mut w = game();
        at_pos(&mut w, 9, 0., 0.);
        aim(&mut w, 9, Slot::Q, 950., 0.);
        let finish = w.s.heroes[9].cast.unwrap().finish;
        go(&mut w, finish + 1);
        let p = w.s.shots.iter().next().unwrap();
        let r = p.radius + w.s.units[w.actor(0)].radius;
        let x = p.pos.x + (r * r - 80. * 80.).sqrt();
        // Opposite sides of the ray ensure the two bodies do not displace one another.
        let (near, far) = if reverse { (0, 1) } else { (1, 0) };
        let first = at_pos(&mut w, near, x + 5., 80.);
        let second = at_pos(&mut w, far, x + 20., -80.);
        w.s.units[second].radius = w.s.units[first].radius;
        if reverse {
            w.s.units.reverse_rows();
            w.rebuild_index();
        }
        go(&mut w, 1);
        assert!(w.s.units[first].root > w.tick());
        assert_eq!(w.s.units[second].root, 0);
        assert_eq!(
            w.trace().iter().filter(|x| x.source == w.actor(9)).count(),
            1
        );
    }
}

#[test]
fn t3_one_tick_late_shield_cannot_reverse_damage() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[3] = Champion::Lux;
    let mut w = game_with_config(cfg);
    let victim = at_pos(&mut w, 0, 0., 0.);
    at_pos(&mut w, 8, -340., 0.);
    at_pos(&mut w, 3, 0., -585.);
    aim(&mut w, 8, Slot::Q, 600., 0.);
    go(&mut w, 1);
    aim(&mut w, 3, Slot::W, 0., 480.);
    go(&mut w, ms(250) + 6);
    assert_eq!(
        w.trace().iter().find(|h| h.target == victim).unwrap().loss,
        80.
    );
    assert_eq!(w.s.units[victim].shield, 0.);
    go(&mut w, 1);
    assert_eq!(w.s.units[victim].shield, 40.);
    assert_eq!(w.s.units[victim].hp, 4920.);
}

#[test]
fn t3_area_and_flying_shield_share_one_primary_batch() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[3] = Champion::Lux;
    let mut w = game_with_config(cfg);
    let v = at_pos(&mut w, 0, 0., 0.);
    at_pos(&mut w, 8, -400., 0.);
    at_pos(&mut w, 3, 0., -585.);
    aim(&mut w, 8, Slot::E, 0., 0.);
    go(&mut w, 30);
    aim(&mut w, 3, Slot::W, 0., 480.);
    go(&mut w, ms(250) + 6);
    assert_eq!(w.s.units[v].shield, 0.);
    aim(&mut w, 8, Slot::E, 0., 0.);
    go(&mut w, 1);
    let h = w.trace().iter().find(|h| h.target == v).unwrap();
    assert_eq!((h.absorbed, h.loss), (40., 25.));
}

#[test]
fn t4_independent_guard_applies_before_shield_debit() {
    let mut w = game();
    let v = w.actor(1);
    aim(&mut w, 1, Slot::W, 0., 0.);
    let guard = &w.s.units[v];
    let (shield, reduction) = (guard.shield, guard.reduction);
    assert!(shield > 0. && reduction > 0.);
    let amount = 500.;
    w.settle(vec![Impact::spell(
        w.actor(8),
        v,
        amount,
        DamageType::Magic,
    )])
    .unwrap();
    let h = &w.trace()[0];
    assert_eq!(h.absorbed, shield);
    assert!((h.loss - (amount * (1. - reduction) - shield)).abs() < 1e-8);
}

#[test]
fn t5_new_carve_stack_only_changes_the_following_batch() {
    for reverse in [false, true] {
        let mut w = game();
        let v = w.actor(0);
        w.s.units[v].armor = 100.;
        w.s.heroes[5].items[0] = crate::catalog::BLACK_CLEAVER;
        for seat in [5, 8] {
            add_basic(
                &mut w,
                seat,
                v,
                if reverse == (seat == 5) { 0.75 } else { 0.25 },
            );
        }
        go(&mut w, 1);
        let losses = w
            .trace()
            .iter()
            .filter(|e| e.target == v)
            .map(|e| e.loss)
            .collect::<Vec<_>>();
        assert_eq!(losses, [50., 50.]);
        assert!(w.s.units[v].carve_reduction > 0.);
        add_basic(&mut w, 8, v, 0.5);
        go(&mut w, 1);
        assert!(w.trace().iter().find(|e| e.target == v).unwrap().loss > 50.);
    }
}

#[test]
fn t6_same_tick_kill_and_last_shield_point_ignore_projectile_fraction() {
    let mut result = None;
    for ordering in [[5, 8], [8, 5]] {
        for first in [5, 8] {
            let mut w = game();
            let v = w.actor(0);
            w.s.units[v].hp = 20.;
            w.s.units[v].overheal = 30.;
            for seat in ordering {
                add_basic(&mut w, seat, v, if seat == first { 0.1 } else { 0.9 });
            }
            go(&mut w, 1);
            let hits = w
                .trace()
                .iter()
                .filter(|e| e.target == v)
                .collect::<Vec<_>>();
            assert_eq!(hits.len(), 2);
            assert_eq!(hits.iter().map(|e| e.absorbed).sum::<f64>(), 30.);
            assert_eq!(hits.iter().filter(|e| e.lethal).count(), 1);
            let winner = hits.iter().find(|e| e.lethal).unwrap().credited.unwrap();
            assert_eq!(*result.get_or_insert(winner), winner);
        }
    }
}

#[test]
fn t7_heal_precedes_damage_but_lifesteal_cannot_resurrect() {
    for hp in [10., 4990.] {
        let mut w = game();
        let v = w.actor(0);
        w.s.units[v].hp = hp;
        w.summoner(0, CommandKind::Heal(w.s.units[v].pos)).unwrap();
        add_basic(&mut w, 8, v, 0.5);
        go(&mut w, 1);
        assert_eq!(w.s.units[v].hp, (hp + 220.).min(5000.) - 100.);
    }
    let mut w = game();
    let (a, b) = (w.actor(0), w.actor(8));
    for (seat, id) in [(0, a), (8, b)] {
        w.s.units[id].hp = 30.;
        w.s.heroes[seat].lifesteal = 1.;
    }
    add_basic(&mut w, 0, b, 0.25);
    add_basic(&mut w, 8, a, 0.75);
    go(&mut w, 1);
    assert_eq!((w.s.units[a].hp, w.s.units[b].hp), (0., 0.));
    assert_eq!(w.trace().iter().filter(|e| e.lethal).count(), 2);
}

#[test]
fn t8_stun_before_or_on_charge_release() {
    for earlier in [true, false] {
        let mut w = game();
        let v = at_pos(&mut w, 7, 0., 0.);
        aim(&mut w, 7, Slot::Q, 600., 0.);
        go(&mut w, 10);
        let mut stun = Impact::spell(w.actor(0), v, 20., DamageType::Magic);
        stun.stun = sec(1);
        if earlier {
            w.s.magic.immediate.push(stun);
        }
        go(&mut w, 1);
        let t = w.tick();
        if !earlier {
            w.s.magic.immediate.push(stun);
        }
        let result = w.release_charge(7, Point::new(600., 0.));
        assert_eq!(
            result,
            if earlier {
                Err(Reject::Disabled)
            } else {
                Ok(())
            }
        );
        go(&mut w, 1);
        assert!(w.s.units[v].stunned > w.tick());
        assert!(w.s.heroes[7].runtime.phase.is_none());
        let n = w
            .observe(7)
            .unwrap()
            .events
            .iter()
            .filter(|e| e.tick == t && e.source == Some(v) && e.kind == EventKind::Release(Slot::Q))
            .count();
        assert_eq!(n, usize::from(!earlier));
    }
}

#[test]
fn damage_context_keeps_input_mitigation_absorption_and_cause_separate() {
    let mut w = game();
    let v = w.actor(0);
    let a = w.actor(8);
    w.s.units[v].mr = 100.;
    w.s.units[v].overheal = 10.;
    w.s.units[v].reflect = 0.5;
    go(&mut w, 3);
    for _ in 0..2 {
        let n = w.trace().len();
        w.settle(vec![Impact::spell(a, v, 100., DamageType::Magic)])
            .unwrap();
        let hit = &w.trace()[n];
        let reflected = &w.trace()[n + 1];
        let context = hit.context.as_ref().unwrap();
        assert_eq!(
            (
                context.raw_damage,
                context.pre_mitigation,
                context.post_mitigation
            ),
            (100., 100., 50.)
        );
        assert_eq!(context.damage_type, DamageType::Magic);
        assert_eq!(context.target_life, w.s.units[v].life);
        assert_eq!(hit.when, w.tick());
        assert_eq!(hit.absorbed + hit.loss, 50.);
        assert_eq!(reflected.loss, hit.loss / 2.);
        assert_eq!(hit.root_event_id, hit.event_id);
        assert_eq!(reflected.root_event_id, hit.event_id);
        assert_eq!(reflected.parent_event_id, Some(hit.event_id));
        assert_eq!(reflected.depth, 1);
        assert!(reflected.context.as_ref().unwrap().reflected);
        assert_eq!(
            reflected.context.as_ref().unwrap().target_life,
            w.s.units[a].life
        );
    }
}

#[test]
fn damage_context_does_not_confuse_spell_block_and_shield() {
    let mut w = game();
    let v = w.actor(0);
    let a = w.actor(8);
    w.s.units[v].block_until = 100;
    w.s.units[v].overheal = 200.;
    for _ in 0..2 {
        w.settle(vec![Impact::spell(a, v, 100., DamageType::Magic)])
            .unwrap();
    }
    let [a, b] = w.trace() else {
        panic!("two spell contacts expected")
    };
    assert!(a.blocked && a.cc_blocked);
    assert!(!b.blocked && !b.cc_blocked);
    assert_eq!((a.loss, b.loss, w.s.units[v].overheal), (0., 0., 100.));
    assert_eq!(
        (
            a.context.unwrap().post_mitigation,
            b.context.unwrap().post_mitigation
        ),
        (100., 100.)
    );
}

#[test]
fn triggered_item_damage_links_to_exact_original_hit() {
    let mut w = game();
    let (a, v) = (w.actor(0), w.actor(8));
    w.s.heroes[8].items[0] = 3075;
    w.refresh_stats(8);
    basic(&mut w, a, v);
    let direct = &w.trace()[0];
    let thorn = w
        .trace()
        .iter()
        .find(|e| e.source == v && e.target == a)
        .unwrap();
    assert_eq!(thorn.parent_event_id, Some(direct.event_id));
    assert_eq!(thorn.root_event_id, direct.event_id);
    assert!(thorn.context.unwrap().reflected);
}
