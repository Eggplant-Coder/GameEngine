//! Data flow and lifecycle contracts added during the migration.
use super::*;
use crate::{
    definitions::{Reapply, Scope},
    duels::install_test_catalog,
};

pub(super) fn spell<'a>(
    c: &'a mut Catalog,
    champion: &str,
    slot: usize,
) -> &'a mut SpellDefinition {
    &mut c
        .kits
        .iter_mut()
        .find(|kit| kit.key == champion)
        .unwrap()
        .spells[slot]
}

#[test]
fn invalid_bindings_fail_before_world_creation() {
    for case in 0..10 {
        let mut c = read_catalog(PACK).unwrap();
        match case {
            0 => spell(&mut c, "morgana", 2).effects[0].interval_ms = 500,
            1 => {
                spell(&mut c, "morgana", 2)
                    .area_mut()
                    .unwrap()
                    .first_pulse_ms = Some(5001)
            }
            2 => spell(&mut c, "morgana", 2).effects[0].triggers[0] = Trigger::OnUse,
            3 => {
                spell(&mut c, "darius", 0).effects[0]
                    .stacking
                    .as_mut()
                    .unwrap()
                    .scope = Scope::Target
            }
            4 => spell(&mut c, "darius", 0).effects[0].key = "bad_reference".to_owned(),
            5 => spell(&mut c, "darius", 0).effects[0].key = "noxian_might".to_owned(),
            6 => spell(&mut c, "lux", 1).effects[1].duration_ms = 0,
            7 => spell(&mut c, "morgana", 1).effects[1]
                .duration_by_rank_ms
                .pop()
                .map(|_| ())
                .unwrap(),
            8 => {
                c.items.iter_mut().find(|it| it.id == 2003).unwrap().effects[0]
                    .stacking
                    .as_mut()
                    .unwrap()
                    .on_reapply = Reapply::Refresh
            }
            _ => spell(&mut c, "lux", 3)
                .effects
                .retain(|e| e.triggers[0] != Trigger::OnProjectileArrival),
        }
        assert!(!c.valid(), "invalid case {case} was accepted");
    }
}

#[test]
fn potion_amount_period_and_lifetime_come_from_content() {
    let mut c = read_catalog(PACK).unwrap();
    let e = &mut c.items.iter_mut().find(|it| it.id == 2003).unwrap().effects[0];
    e.duration_ms = 396;
    e.interval_ms = 132;
    e.first_pulse_ms = Some(132);
    e.basic_effects[0] = BasicEffect::Heal {
        policy: None,
        amount: Formula::fixed(7.),
    };
    let (mut w, a, _) = duel(0, 460.);
    install_test_catalog(&mut w, c);
    w.s.units[a].hp = 2000.;
    w.s.heroes[0].items[0] = 2003;
    w.use_item(0, 0, Point::ZERO).unwrap();
    let mut progress = vec![];
    for t in 0..15 {
        go(&mut w, 1);
        if w.s.units[a].hp > 2000. + 7. * progress.len() as f64 {
            progress.push(t);
        }
    }
    assert_eq!(progress, [4, 8, 12]);
    close(w.s.units[a].hp, 2021.);
    assert!(w.s.effects.potions[0].is_none());
}

#[test]
fn pulse_and_formula_follow_modified_area_without_doubling() {
    let mut c = read_catalog(PACK).unwrap();
    let w_spell = spell(&mut c, "morgana", 2);
    let area = w_spell.area_mut().unwrap();
    area.radius = 120.;
    area.duration_ms = 1000;
    area.interval_ms = 250;
    area.first_pulse_ms = Some(0);
    area.max_pulses = Some(4);
    let BasicEffect::Damage { amount, .. } = &mut w_spell.effects[0].basic_effects[0] else {
        panic!()
    };
    amount.by_rank = vec![20.];
    amount.missing_hp_multiplier = 0.;
    amount.ap = 0.5;
    let (mut w, a, b) = duel(9, 400.);
    let outside = at_pos(&mut w, 1, 655., 0.);
    install_test_catalog(&mut w, c);
    w.s.heroes[9].ap = 40.;
    aim(&mut w, 9, Slot::W, 400., 0.);
    let mut log = hits(&mut w, a, b, 9);
    w.s.heroes[9].ap = 900.;
    log.extend(hits(&mut w, a, b, 36));
    assert_eq!(log, [(8, 40.), (16, 40.), (24, 40.), (31, 40.)]);
    close(w.s.units[outside].hp, 5000.);
}

#[test]
fn projectile_control_and_damage_are_separate_rules() {
    let mut c = read_catalog(PACK).unwrap();
    let spell = spell(&mut c, "lux", 1);
    spell.effects.swap(0, 1);
    spell.effects[0].duration_ms = 330;
    let BasicEffect::Damage { amount, .. } = &mut spell.effects[1].basic_effects[0] else {
        panic!()
    };
    amount.by_rank = vec![37.];
    amount.ap = 0.;
    let (mut w, a, b) = duel(8, 410.);
    install_test_catalog(&mut w, c);
    aim(&mut w, 8, Slot::Q, 1000., 0.);
    let log = hits(&mut w, a, b, 19);
    losses(&log, &[37.]);
    assert_eq!(w.s.units[b].root, log[0].0 + 10);
}

#[test]
fn offset_shadows_apply_once_inside_overlap_and_survive_restore() {
    let (mut w, owner, b) = duel(9, 410.);
    let side = at_pos(&mut w, 1, 875., 0.);
    aim(&mut w, 9, Slot::W, 380., 0.);
    go(&mut w, 23);
    // Deliberately overlap without waiting for a second real cooldown.
    w.s.heroes[9].ready[1] = 0;
    aim(&mut w, 9, Slot::W, 650., 0.);
    go(&mut w, 9);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let mut near = vec![];
    let mut far = vec![];
    for tick in 32..190 {
        go(&mut w, 1);
        go(&mut copy, 1);
        assert_eq!(copy.trace(), w.trace());
        for hit in w.trace().iter().filter(|e| e.source == owner) {
            if hit.target == b {
                near.push(tick)
            }
            if hit.target == side {
                far.push(tick)
            }
        }
    }
    // Oldest field ends at 160. The other field keeps its own phase.
    assert_eq!(near, [39, 54, 69, 84, 99, 115, 130, 145, 168]);
    assert_eq!(far, [47, 62, 77, 92, 107, 122, 138, 153, 168]);
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn two_different_morganas_keep_their_own_damage() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[8] = Champion::Morgana;
    let mut w = game_with_config(cfg);
    let a = at_pos(&mut w, 9, -300., 0.);
    let c = at_pos(&mut w, 8, 300., 0.);
    let b = at_pos(&mut w, 0, 0., 0.);
    for seat in [8, 9] {
        aim(&mut w, seat, Slot::W, 0., 0.);
    }
    go(&mut w, 9);
    let mut sources: Vec<_> = w
        .trace()
        .iter()
        .filter(|hit| hit.target == b)
        .map(|e| e.source)
        .collect();
    sources.sort();
    assert_eq!(sources, [c, a]);
    close(w.s.units[b].hp, 4982.);
}

#[test]
fn lux_e_slow_outlives_exit_and_detonation_happens_once() {
    let (mut w, a, b) = duel(8, 600.);
    aim(&mut w, 8, Slot::E, 600., 0.);
    assert!(hits(&mut w, a, b, 36).is_empty());
    let end = w.s.units[b].slow_until;
    assert_eq!(end, 35 + sec(1));
    at_pos(&mut w, 0, 1200., 0.);
    go(&mut w, 16);
    assert_eq!(w.s.units[b].slow_until, end);
    go(&mut w, sec(1));
    assert_eq!(w.s.units[b].slow_until, 0);
    at_pos(&mut w, 0, 600., 0.);
    let stop = w.s.magic.areas[0].until;
    let n = stop - w.tick();
    go(&mut w, n);
    // At the exact expiry boundary, manual recast is no longer available.
    // The already-scheduled natural detonation still has to fire exactly once.
    let mana = w.s.heroes[8].mana;
    assert_eq!(point(&mut w, 8, Slot::E, 500., 0.), Err(Reject::Cooldown));
    close(w.s.heroes[8].mana, mana);
    losses(&hits(&mut w, a, b, 15), &[65.]);
    assert!(w.s.magic.areas.is_empty());
}

#[test]
fn lux_w_never_extends_an_unrelated_shield() {
    let (mut w, a, _) = duel(8, 700.);
    let ally = at_pos(&mut w, 9, 430., 0.);
    w.s.effects
        .apply(ally, &mut w.s.units[ally], a, 0, Status::Shield, 60, 19.);
    aim(&mut w, 8, Slot::W, 1175., 0.);
    go(&mut w, 50);
    close(w.s.units[ally].shield, 99.);
    go(&mut w, 11);
    close(w.s.units[ally].shield, 80.);
}

#[test]
fn five_stacks_activate_might_before_the_bleed_snapshot() {
    let (mut w, a, b) = duel(6, 210.);
    let c = at_pos(&mut w, 1, 0., 280.);
    for _ in 0..5 {
        basic(&mut w, a, b);
    }
    close(w.s.heroes[6].bonus_ad, 85.);
    basic(&mut w, a, c);
    for id in [b, c] {
        let row = &w.s.effects.marks_on(id)[w.mark_index(a, id, MarkKind::Bleed).unwrap()];
        assert_eq!(row.stacks, 5);
        close(row.amount, 5. * (5.75 + 0.0625 * 85.));
    }
}

#[test]
fn every_p_q_w_e_r_has_an_effect_and_rejects_empty_payloads() {
    let mut c = read_catalog(PACK).unwrap();
    let mut empty = vec![];
    for kit in &c.kits {
        for a in &kit.spells {
            if a.effects.is_empty() {
                empty.push(a.name.as_str());
            }
        }
    }
    assert!(
        empty.is_empty(),
        "missing bindings for {} slots: {empty:?}",
        empty.len()
    );
    let mut tested = 0;
    for i in 0..c.kits.len() {
        for j in 0..5 {
            let defs = std::mem::take(&mut c.kits[i].spells[j].effects);
            assert!(!c.valid(), "accepted empty {}", c.kits[i].spells[j].name);
            c.kits[i].spells[j].effects = defs;
            tested += 1;
        }
    }
    assert_eq!(tested, Champion::COUNT * 5);
    assert!(c.valid());
}
