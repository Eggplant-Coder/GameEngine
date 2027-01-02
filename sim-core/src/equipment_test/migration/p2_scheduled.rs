//! One World per scenario, with admitted item hits and a separate queue-level test.
use super::*;
use crate::{AttackTag, scheduled::DelayedDamage};

fn echo(n: usize) -> (World, EntityId, EntityId, Vec<EntityId>, f64) {
    let mut w = fixture();
    equip(&mut w, 1, &[6655]);
    let (a, b) = (w.actor(1), w.actor(5));
    let mut ids = vec![];
    for i in 0..n {
        let mut minion = Unit::blank(
            Kind::Melee,
            Team::Red,
            Point::new(300. + 60. * i as f64, 0.),
            2000 + i as u64,
        );
        minion.max_hp = 2000.;
        minion.hp = 2000.;
        minion.mr = 0.;
        ids.push(w.s.units.insert(minion));
    }
    w.rebuild_index();
    w.s.tick = 100;
    let raw = 75. + 0.05 * w.s.heroes[1].ap;
    let h = Impact::spell(a, b, 10., DamageType::Magic);
    w.settle(vec![h, h]).unwrap();
    close(
        w.s.units[b].hp,
        10000. - 20. - raw * (1. + 0.2 * 5usize.saturating_sub(n) as f64),
    );
    assert_eq!(w.s.heroes[1].gear.active_until(6655), 100 + sec(12));
    (w, a, b, ids, raw)
}

fn advance(w: &mut World, t: u32) {
    assert_eq!(w.step_ticks(t), Ok(t));
}

fn restore(w: &World) -> World {
    World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap()
}

#[test]
fn luden_single_charge_uses_only_eligible_secondaries_and_ticks_16_once() {
    for n in [0, 2, 5, 7] {
        let (mut w, a, _, ids, raw) = echo(n);
        assert!(w.s.effects.periodic.is_empty());
        assert_eq!(w.s.scheduled.len(), n.min(5));
        advance(&mut w, 15);
        assert!(ids.iter().all(|id| w.s.units[*id].hp == 2000.));
        let mut copy = restore(&w);
        for g in [&mut w, &mut copy] {
            advance(g, 1);
            assert!(g.trace().is_empty());
            advance(g, 1);
            assert_eq!(g.trace().len(), n.min(5));
            for (i, id) in ids.iter().enumerate() {
                close(g.s.units[*id].hp, 2000. - if i < 5 { raw } else { 0. });
            }
            for e in g.trace() {
                assert_eq!(e.source, a);
                let c = e.context.unwrap();
                assert_eq!(
                    (c.tag, c.damage_type),
                    (AttackTag::Periodic, DamageType::Magic)
                );
                close(c.raw_damage, raw);
            }
            advance(g, 1);
            assert!(g.trace().is_empty());
            assert_eq!(g.s.heroes[1].gear.active_until(6655), 100 + sec(12));
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn echo_preserves_predeath_damage_and_tracks_target_life_not_radius() {
    for respawn in [false, true] {
        let (mut w, a, _, ids, raw) = echo(5);
        let original_life = w.s.units[a].life;
        advance(&mut w, 8);
        w.settle(vec![Impact::spell(w.actor(5), a, 20000., DamageType::True)])
            .unwrap();
        assert!(!w.s.units[a].alive());
        assert_eq!(w.s.heroes[1].deaths, 1);
        w.s.heroes[1].ap += 700.;
        w.s.units[ids[0]].pos = Point::new(-2300., 1200.);
        w.s.units[ids[1]].life += 1;
        w.s.units[ids[2]].hp = 0.;
        let recycled = w.s.units.remove(ids[3]).unwrap();
        let other = w.s.units.insert(recycled);
        assert_eq!(other.slot, ids[3].slot);
        assert_ne!(other.generation, ids[3].generation);
        if respawn {
            // Only shorten the fixture's death timer, leaving normal respawn
            // and entity lifetime handling in charge of changing the life.
            w.s.heroes[1].respawn_tick = 111;
        }
        w.s.effects.apply(
            ids[4],
            &mut w.s.units[ids[4]],
            ids[4],
            108,
            Status::Shield,
            120,
            40.,
        );
        w.rebuild_index();
        advance(&mut w, 8);
        assert_eq!(w.s.units[a].alive(), respawn);
        assert_eq!(w.s.units[a].life, original_life + u32::from(respawn));
        let mut copy = restore(&w);
        for g in [&mut w, &mut copy] {
            advance(g, 1);
            let hits = g.trace();
            assert_eq!(hits.len(), 2);
            let outside = hits.iter().find(|e| e.target == ids[0]).unwrap();
            close(outside.loss, raw);
            assert_eq!(outside.context.unwrap().source_life, Some(original_life));
            let shielded = hits.iter().find(|e| e.target == ids[4]).unwrap();
            close(shielded.absorbed, 40.);
            close(shielded.loss, raw - 40.);
            assert!(hits.iter().all(|h| h.parent_event_id.is_some()));
            advance(g, 3);
            assert!(g.trace().is_empty());
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn echo_never_uses_a_recycled_source_or_retargets_stasis() {
    let (mut w, a, _, ids, _) = echo(1);
    let replacement = w.s.units.remove(a).unwrap();
    let other = w.s.units.insert(replacement);
    assert_ne!(other, a);
    // The fixture deliberately breaks the owner's seat. Run only delivery.
    w.s.tick = 116;
    let mut hits = vec![];
    w.scheduled_hits(&mut hits);
    assert!(hits.is_empty());
    close(w.s.units[ids[0]].hp, 2000.);

    let mut g = fixture();
    equip(&mut g, 1, &[6655]);
    let (a, b, c) = (g.actor(1), g.actor(5), g.actor(6));
    g.s.units[c].pos = Point::new(400., 0.);
    g.settle(vec![Impact::spell(a, b, 10., DamageType::Magic)])
        .unwrap();
    advance(&mut g, 15);
    g.s.heroes[6].gear.stasis = 19;
    let hp = g.s.units[c].hp;
    advance(&mut g, 5);
    close(g.s.units[c].hp, hp);
}

#[test]
fn independent_deliveries_do_not_refresh_each_other() {
    for second in [100, 104] {
        let mut w = fixture();
        let (a, b) = (w.actor(1), w.actor(5));
        w.s.tick = 100;
        // Test the scheduler directly; never bypass a real item cooldown.
        let submit = |w: &mut World, damage: f64| {
            w.settle(vec![Impact::spell(a, b, 1., DamageType::True)])
                .unwrap();
            let e = *w.trace().last().unwrap();
            w.schedule_damage(
                &e,
                a,
                b,
                528,
                DelayedDamage::Echo {
                    index: 0,
                    school: School::Magic,
                    amount: damage,
                },
            );
        };
        submit(&mut w, 80.);
        let first = w.s.scheduled[0].clone();
        assert!(!w.post_action(first.clone()));
        advance(&mut w, second - 100);
        assert!(!w.post_action(first.clone()));
        submit(&mut w, 85.);
        assert_eq!(w.s.scheduled.len(), 2);
        assert_ne!(w.s.scheduled[0].id(), w.s.scheduled[1].id());
        let remaining = 115 - w.tick();
        advance(&mut w, remaining);
        let mut copy = restore(&w);
        for g in [&mut w, &mut copy] {
            let mut observed = vec![];
            for tick in 115..=121 {
                advance(g, 1);
                // Trace is per-tick scratch, not part of a snapshot.
                for e in g.trace() {
                    observed.push((tick, e.context.unwrap().raw_damage))
                }
                if tick == 116 {
                    assert!(!g.post_action(first.clone()));
                    *g = restore(g);
                    assert!(!g.post_action(first.clone()));
                }
            }
            assert_eq!(observed, [(116, 80.), (second + 16, 85.)]);
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn elder_execute_is_locked_once_and_reads_current_health_and_protection() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(91)).unwrap();
    let (a, b) = (w.actor(1), w.actor(5));
    for (id, x) in [(a, -300.), (b, 0.)] {
        let u = &mut w.s.units[id];
        u.pos = Point::new(x, 0.);
        u.previous = u.pos;
    }
    w.rebuild_index();
    w.s.heroes[1].buffs.elder = sec(20);
    w.s.units[b].hp = w.s.units[b].max_hp * 0.18;
    let hit = Impact::spell(a, b, 1., DamageType::True);
    w.settle(vec![hit, hit]).unwrap();
    assert_eq!(w.s.scheduled.len(), 1);
    assert_eq!(w.s.effects.periodic.len(), 1);
    assert_eq!(w.s.units[b].elder_lock, at(w.rules.objectives.elder_lock));
    let delay = at(w.rules.objectives.elder_delay);
    advance(&mut w, delay - 1);
    let mut copy = restore(&w);
    for g in [&mut w, &mut copy] {
        let v = &mut g.s.units[b];
        v.hp = v.max_hp;
        g.s.effects
            .apply(b, v, b, delay - 1, Status::Shield, delay + 4, 150.);
        advance(g, 1);
        assert!(g.s.units[b].alive());
        advance(g, 1);
        let hits: Vec<_> = g.trace().iter().filter(|h| h.target == b).collect();
        assert_eq!(hits.len(), 1);
        let execution = hits[0];
        assert!(execution.lethal);
        assert_eq!(execution.context.unwrap().damage_type, DamageType::True);
        close(execution.absorbed, 150.);
        close(
            execution.context.unwrap().raw_damage,
            g.s.units[b].max_hp + 151.,
        );
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn one_damage_event_can_launch_elder_and_echo_on_the_same_deadline() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(92)).unwrap();
    let (owner, primary, secondary) = (w.actor(1), w.actor(5), w.actor(6));
    equip(&mut w, 1, &[6655]);
    w.s.heroes[1].buffs.elder = sec(20);
    for (id, x) in [(owner, -300.), (primary, 0.), (secondary, 320.)] {
        let u = &mut w.s.units[id];
        u.pos = Point::new(x, 0.);
        u.previous = u.pos;
    }
    w.s.units[primary].max_hp = 10000.;
    w.s.units[primary].hp = 1000.;
    w.s.units[secondary].mr = 0.;
    w.rebuild_index();
    w.settle(vec![Impact::spell(owner, primary, 1., DamageType::True)])
        .unwrap();
    let event = w.trace()[0].event_id;
    assert_eq!(w.s.scheduled.len(), 2);
    assert_ne!(w.s.scheduled[0].id(), w.s.scheduled[1].id());
    assert!(w.s.scheduled.iter().all(|job| job.due == 16));
    let raw = 75. + w.s.heroes[1].ap * 0.05;
    advance(&mut w, 15);
    // Raise the target's MR during the delay. Damage is mitigated at contact.
    w.s.units[secondary].mr = 100.;
    let mut copy = restore(&w);
    for g in [&mut w, &mut copy] {
        advance(g, 2);
        let hits = g.trace();
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|e| e.parent_event_id == Some(event)));
        let execute = hits.iter().find(|e| e.target == primary).unwrap();
        let echo = hits.iter().find(|e| e.target == secondary).unwrap();
        assert!(execute.lethal);
        assert_ne!(execute.event_id, echo.event_id);
        close(echo.context.unwrap().raw_damage, raw);
        close(echo.loss, raw / 2.);
        assert!(g.s.scheduled.is_empty());
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn repeated_damage_notification_cannot_manufacture_a_fresh_deadline() {
    let mut w = fixture();
    let (a, b) = (w.actor(1), w.actor(5));
    w.s.tick = 100;
    w.settle(vec![Impact::spell(a, b, 1., DamageType::True)])
        .unwrap();
    let event = *w.trace().last().unwrap();
    let send = |w: &mut World, amount| {
        w.schedule_damage(
            &event,
            a,
            b,
            528,
            DelayedDamage::Echo {
                index: 0,
                school: School::Magic,
                amount,
            },
        )
    };
    send(&mut w, 80.);
    send(&mut w, 150.);
    assert_eq!(w.s.scheduled.len(), 1);
    advance(&mut w, 4);
    send(&mut w, 250.);
    assert_eq!(w.s.scheduled.len(), 1);
    advance(&mut w, 13);
    assert_eq!(w.trace().len(), 1);
    close(w.trace()[0].context.unwrap().raw_damage, 80.);
    w = restore(&w);
    send(&mut w, 350.);
    assert!(w.s.scheduled.is_empty());
}

#[test]
fn a_scheduled_action_survives_restore_but_not_corruption_or_budget_failure() {
    let (mut w, _, _, _, _) = echo(2);
    let mut bad = w.clone();
    bad.s.scheduled.push(bad.s.scheduled[0].clone());
    assert!(matches!(
        World::restore(bad.route(), &bad.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
    for invalid in [0, 100, 117, u32::MAX] {
        let mut bad = w.clone();
        bad.s.scheduled[0].due = invalid;
        assert!(matches!(
            World::restore(bad.route(), &bad.snapshot().unwrap()),
            Err(Reject::InvalidSnapshot)
        ));
    }
    advance(&mut w, 16);
    let mut fork = restore(&w);
    w.dispatch.budget.per_tick = 0;
    assert_eq!(w.step_ticks(1), Err(Reject::Capacity));
    advance(&mut fork, 1);
    assert_eq!(fork.trace().len(), 2);
    assert!(fork.s.scheduled.is_empty());
}

#[test]
fn zero_delay_without_a_later_phase_is_rejected_by_content_validation() {
    let mut rules = read_catalog(PACK).unwrap();
    rules.objectives.elder_delay = 0.;
    assert!(!rules.valid());
    let mut rules = read_catalog(PACK).unwrap();
    let item = rules.items.iter_mut().find(|i| i.id == 6655).unwrap();
    let BasicEffect::Bounce { delay_ms, .. } = &mut item.effects[0].basic_effects[1] else {
        panic!("missing bounce")
    };
    *delay_ms = 0;
    assert!(!rules.valid());
}
