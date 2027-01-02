//! Contract failures reproduced against Engine 703cd56 before the effect migration.
//! IDs and original measurements are in docs/SKILL_REVIEW.md.
use super::*;
use crate::effects::Status;

fn wounds(w: &mut World, source: EntityId, target: EntityId) {
    w.s.effects.apply(
        target,
        &mut w.s.units[target],
        source,
        w.s.tick,
        Status::Wounds,
        w.s.tick + sec(3),
        0.4,
    );
    close(w.s.units[target].healing(w.tick()), 0.60);
}

#[test]
// G1
fn garen_p_epic_monster_damage_interrupts_regeneration() {
    let (mut w, g, _) = duel(1, 500.);
    let mut baron = Unit::blank(Kind::Monster, Team::Neutral, Point::new(315., 0.), 9876);
    baron.monster = Some(MonsterKind::Baron);
    baron.hp = 5000.;
    baron.max_hp = 5000.;
    let src = w.s.units.insert(baron);
    w.rebuild_index();
    basic(&mut w, src, g);
    assert!(w.s.units[g].hp < 5000.);
    assert_eq!(w.s.heroes[1].passive_until, sec(8));
}

#[test]
// G2
fn garen_e_guaranteed_crit_increases_first_spin() {
    let first = |crit| {
        let (mut w, a, b) = duel(1, 210.);
        w.s.units[a].ad = 100.;
        w.s.heroes[1].gear.crit = crit;
        aim(&mut w, 1, Slot::E, 0., 0.);
        hits(&mut w, a, b, 19)[0].1
    };
    let normal = first(0.);
    close(normal, 55.);
    close(first(1.), normal * 1.3);
}

#[test]
// G3
fn garen_e_haste_still_applies_when_spin_ends() {
    let (mut w, _, _) = duel(1, 150.);
    w.s.heroes[1].items[0] = 3067; // 10 ability haste
    w.refresh_stats(1);
    aim(&mut w, 1, Slot::E, 0., 0.);
    go(&mut w, sec(3) + 1);
    assert!(w.s.heroes[1].spin.is_none());
    assert_eq!(w.s.heroes[1].ready[2] - sec(3), 248); // ceil(9000 / 1.1 / 33)
}

#[test]
// G4
fn garen_r_yi_vanish_during_cast_cancels_without_cooldown() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[5] = Champion::MasterYi;
    let mut w = game_with_config(cfg);
    let g = at_pos(&mut w, 1, 0., 0.);
    let yi = at_pos(&mut w, 5, 270., 0.);
    for (seat, slot, target, tick) in [(1, Slot::R, yi, 0), (5, Slot::Q, g, 2)] {
        w.submit(
            w.seat(seat).unwrap(),
            Command {
                route: w.route(),
                seat,
                seq: 1,
                tick,
                kind: CommandKind::Cast {
                    slot,
                    point: w.s.units[target].pos,
                    target: Some(target),
                },
            },
        )
        .unwrap();
    }
    go(&mut w, 3);
    assert_eq!(w.s.heroes[1].cast.unwrap().finish, ms(435));
    assert!(w.s.units[yi].untargetable > ms(435));
    let log = hits(&mut w, g, yi, 15);
    assert!(
        log.is_empty() && w.s.heroes[1].ready[3] <= w.tick(),
        "damage={log:?} ready={} now={}",
        w.s.heroes[1].ready[3],
        w.tick()
    );
}

#[test]
// Y1
fn master_yi_r_extension_keeps_haste_and_slow_immunity() {
    let (mut w, a, b) = duel(2, 180.);
    aim(&mut w, 2, Slot::R, 0., 0.);
    go(&mut w, sec(1));
    w.settle(vec![Impact::spell(a, b, 8000., DamageType::True)])
        .unwrap();
    go(&mut w, sec(7));
    let u = &w.s.units[a];
    let end = w.s.heroes[2].runtime.ultimate;
    assert!(end > w.tick());
    assert!(
        u.haste_until > w.tick() && u.slow_immune > w.tick(),
        "now={} ultimate={end} haste={} immune={}",
        w.tick(),
        u.haste_until,
        u.slow_immune
    );
}

#[test]
// Y2
fn master_yi_r_exact_thirty_percent_has_no_phantom_tick() {
    let (mut w, a, b) = duel(2, 180.);
    go(&mut w, 10);
    w.s.heroes[2].ready[1] = 110;
    w.settle(vec![Impact::spell(a, b, 8000., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.heroes[2].ready[1] - w.tick(), 30);
}

#[test]
// D1
fn darius_q_wounds_reduce_outer_heal_without_changing_hit() {
    let check = |debuff| {
        let (mut w, a, b) = duel(6, 420.);
        if debuff {
            wounds(&mut w, b, a);
        }
        aim(&mut w, 6, Slot::Q, 0., 0.);
        go(&mut w, ms(750));
        // No natural regeneration on tick 23. Set missing health at contact.
        w.s.units[a].hp = 4000.;
        go(&mut w, 1);
        assert!(w.s.units[b].hp < 5000.);
        close(5000. - w.s.units[b].hp, 50. + w.s.units[a].ad);
        w.s.units[a].hp - 4000.
    };
    close(check(false), 170.);
    close(check(true), 102.);
}

#[test]
// D2
fn darius_r_survivor_gets_bleed_after_unamplified_hit() {
    let (mut w, a, b) = duel(6, 270.);
    targeted(&mut w, 6, Slot::R, b);
    losses(&hits(&mut w, a, b, 15), &[125.]);
    assert!(w.s.units[b].alive());
    let marks = w.s.effects.marks_on(b);
    let stacks = marks
        .iter()
        .find(|m| m.owner == a && m.kind == MarkKind::Bleed)
        .map_or(0, |m| m.stacks);
    assert_eq!(stacks, 1);
}

#[test]
// V1
fn vi_r_target_death_during_cast_refunds_cost_and_cooldown() {
    let (mut w, vi, target) = duel(7, 480.);
    let ally = w.actor(5);
    let mana = w.s.heroes[7].mana;
    targeted(&mut w, 7, Slot::R, target);
    go(&mut w, 2);
    w.settle(vec![Impact::spell(ally, target, 7000., DamageType::True)])
        .unwrap();
    go(&mut w, 9);
    assert!(!w.s.units[target].alive());
    close(w.s.units[vi].pos.x, 0.);
    let h = &w.s.heroes[7];
    assert!(
        h.ready[3] <= w.tick() && h.mana == mana,
        "spent={} ready={} now={}",
        mana - h.mana,
        h.ready[3],
        w.tick()
    );
}

#[test]
// L1
fn lux_w_return_refreshes_outbound_balance() {
    let (mut w, _, _) = duel(8, 640.);
    let ally = at_pos(&mut w, 9, 415., 0.);
    aim(&mut w, 8, Slot::W, 1175., 0.);
    let mut arrivals = vec![];
    for t in 0..50 {
        let old = w.s.units[ally].shield;
        go(&mut w, 1);
        if w.s.units[ally].shield > old {
            arrivals.push(t)
        }
    }
    assert_eq!(arrivals.len(), 2);
    close(w.s.units[ally].shield, 80.);
    let boundary = arrivals[0] + ms(2500) + 1;
    let n = boundary - w.tick();
    go(&mut w, n);
    assert!(w.tick() < arrivals[1] + ms(2500));
    close(w.s.units[ally].shield, 80.);
}

#[test]
// L2
fn lux_r_protects_illumination_from_expiring_during_windup() {
    let (mut w, a, b) = duel(8, 430.);
    aim(&mut w, 8, Slot::Q, 800., 0.);
    go(&mut w, sec(6));
    let j = w.mark_index(a, b, MarkKind::Illumination).unwrap();
    let remaining = w.s.effects.marks_on(b)[j].until - w.tick();
    assert!(remaining > 0 && remaining < sec(1));
    aim(&mut w, 8, Slot::R, 1000., 0.);
    let log = hits(&mut w, a, b, sec(1) + 2);
    close(log.iter().map(|e| e.1).sum(), 300. + 130.);
    assert!(w.mark_index(a, b, MarkKind::Illumination).is_some());
}

#[test]
// M1
fn morgana_p_wounds_reduce_siphon_healing() {
    let check = |debuff| {
        let (mut w, a, b) = duel(9, 620.);
        if debuff {
            wounds(&mut w, b, a);
        }
        w.s.units[a].hp = 3000.;
        aim(&mut w, 9, Slot::Q, 1000., 0.);
        for _ in 0..32 {
            let hp = w.s.units[a].hp;
            go(&mut w, 1);
            if let Some(e) = w.trace().iter().find(|e| e.target == b) {
                close(e.loss, 80.);
                assert!(!crate::clock::due(w.tick() - 1, 500));
                return w.s.units[a].hp - hp;
            }
        }
        panic!("no Q hit");
    };
    close(check(false), 14.4);
    close(check(true), 8.64);
}

#[test]
// M2
fn morgana_w_overlapping_zones_same_owner_do_not_stack() {
    let (mut w, a, b) = duel(9, 500.);
    // Five champions each give Soul Siphon refunds. The second cast is
    // available without modifying cooldowns and lands on pulse nine.
    for (i, x, y) in [
        (1, 310., 0.),
        (2, 690., 0.),
        (3, 500., 190.),
        (4, 500., -190.),
    ] {
        at_pos(&mut w, i, x, y);
    }
    aim(&mut w, 9, Slot::W, 500., 0.);
    go(&mut w, 122);
    assert!(w.s.heroes[9].ready[1] <= w.tick());
    aim(&mut w, 9, Slot::W, 500., 0.);
    go(&mut w, 8);
    assert_eq!(w.tick(), 130);
    let log = hits(&mut w, a, b, 1);
    assert_eq!(w.s.magic.areas.len(), 2);
    assert_eq!(log.len(), 1, "same owner and contact tick: {log:?}");
}

#[test]
// Y3
fn master_yi_q_guaranteed_crit_scales_first_and_repeat_marks() {
    let (mut w, a, b) = duel(2, 260.);
    w.s.heroes[2].gear.crit = 1.;
    w.s.units[a].ad = 100.;
    targeted(&mut w, 2, Slot::Q, b);
    let log = hits(&mut w, a, b, 40);
    assert_eq!(log.len(), 4);
    close(log.iter().map(|p| p.1).sum(), 280.);
}

#[test]
// V2
fn vi_e_attack_committed_before_expiry_still_hits_cone() {
    let (mut w, a, b) = duel(7, 180.);
    let c = at_pos(&mut w, 1, 440., 0.);
    w.s.heroes[7].e_charges = 2;
    aim(&mut w, 7, Slot::E, 0., 0.);
    go(&mut w, sec(6) - 1);
    w.s.units[a].order = Order::Attack(b);
    go(&mut w, 1);
    let finish = w.s.units[a]
        .swing
        .expect("attack must start before E expires")
        .finish;
    assert!(finish > sec(6));
    let n = finish + 1 - w.tick();
    go(&mut w, n);
    assert!(w.s.units[b].hp < 5000.);
    assert!(
        w.s.units[c].hp < 5000.,
        "secondary HP = {}",
        w.s.units[c].hp
    );
}

#[test]
// M3
fn morgana_w_refund_tracks_total_cooldown_after_haste() {
    let (mut w, _, _) = duel(9, 520.);
    w.s.heroes[9].items[0] = 3071; // 20 haste, so 12 s becomes 10 s.
    w.refresh_stats(9);
    aim(&mut w, 9, Slot::W, -600., 0.);
    go(&mut w, 12);
    let before = w.s.heroes[9].ready[1];
    assert_eq!(before, sec(10));
    aim(&mut w, 9, Slot::Q, 700., 0.);
    go(&mut w, 28);
    let refunded = before - w.s.heroes[9].ready[1];
    // 500 ms lies between 15 and 16 ticks, never 18.
    assert!((15..=16).contains(&refunded), "refund = {refunded} ticks");
}
