use super::v3_scenarios::scene;
use super::*;
#[test]
fn four_union_samples_and_one_independent_thrust() {
    let mut w = scene(Champion::XinZhao);
    let near = at_pos(&mut w, 5, 95., 0.);
    let back = at_pos(&mut w, 6, -270., 0.);
    let far = at_pos(&mut w, 7, 650., 0.);
    let owner = w.actor(0);
    aim(&mut w, 0, Slot::W, 950., 0.);
    let mut count = vec![];
    let mut ranged = 0;
    for _ in 0..30 {
        let t = w.tick();
        go(&mut w, 1);
        for h in w.trace().iter().filter(|h| h.source == owner) {
            assert_ne!(h.target, back);
            if h.target == near {
                count.push(t)
            }
            if h.target == far {
                ranged += 1
            }
        }
    }
    assert_eq!(&count[..4], &[0, 2, 4, 5]);
    assert_eq!(count.len(), 5);
    assert!(count[4] >= ms(500));
    assert_eq!(ranged, 1);
}
#[test]
fn shared_query_and_counter_primitives_replace_legacy_names() {
    let c = read_catalog(PACK).unwrap();
    let get = |name: &str, i: usize| {
        serde_json::to_string(&c.kits.iter().find(|k| k.key == name).unwrap().spells[i]).unwrap()
    };
    assert!(get("lux", 4).contains("QueryArea"));
    assert!(get("garen", 2).contains("UpdateCounter"));
    assert!(get("masteryi", 0).contains("UpdateCounter"));
    assert!(get("vi", 1).contains("RestoreMana"));
    let k = super::v3_scenarios::submitted(Champion::XinZhao);
    assert!(
        serde_json::to_string(&k.spells[2])
            .unwrap()
            .contains("QueryArea")
    );
}
#[test]
fn killing_a_minion_returns_both_resources_independently() {
    let mut w = scene(Champion::ChoGath);
    let owner = w.actor(0);
    let u = &mut w.s.units[owner];
    u.hp -= 100.;
    let h = &mut w.s.heroes[0];
    h.mana -= 90.;
    let mana = h.mana;
    let hp = w.s.units[owner].hp;
    let victim = w.s.units.insert(state::Unit::blank(
        Kind::Melee,
        Team::Red,
        Point::new(140., 0.),
        999,
    ));
    w.s.units[victim].hp = 1.;
    basic(&mut w, owner, victim);
    assert!(w.s.units[owner].hp > hp);
    assert!(
        (w.s.heroes[0].mana - mana - 6.12).abs() < 0.001,
        "delta={} level={}",
        w.s.heroes[0].mana - mana,
        w.s.heroes[0].level
    );
}

#[test]
fn equipment_modifiers_are_not_extra_hits_or_extra_dispatch_nodes() {
    let c = read_catalog(PACK).unwrap();
    let e = |id| c.items.iter().find(|i| i.id == id).unwrap();
    let shield = serde_json::to_value(e(3190)).unwrap();
    assert!(
        shield["effects"][0]["basic_effects"][0]
            .get("Shield")
            .is_some()
    );
    let shield = e(3053).effect(Trigger::OnLowHealth);
    assert_eq!(shield.basic_effects.len(), 1);
    let hit = e(3153).effect_for(Trigger::OnHit, definitions::Recipient::HitTarget);
    assert!(matches!(hit.basic_effects[0], BasicEffect::Damage { .. }));
    let heal = e(1054).effect(Trigger::OnRegenPulse);
    assert!(matches!(
        heal.basic_effects[0],
        BasicEffect::ResourceRegen { .. }
    ));
    assert_eq!(
        c.jungle
            .companion(Trigger::OnMonsterHit)
            .basic_effects
            .len(),
        1
    );
}

// Regression witnesses for bindings which previously had only spell-level
// coverage. Read the actual World timers, not the graph that produced them.
#[test]
fn trail_impact_and_point_vision_have_separate_extents_and_deadlines() {
    for (seat, slot, x, radius, duration) in [
        (0, Slot::E, 1900., 1000., 500),
        (0, Slot::R, 400., 350., 1000),
        (4, Slot::R, 430., 800., 3000),
        (6, Slot::E, 430., 267.5, 1000),
    ] {
        let mut w = game();
        let owner = at_pos(&mut w, seat, 0., 0.);
        at_pos(&mut w, if seat < 5 { 5 } else { 0 }, x, 0.);
        w.s.heroes[0].e_charges = 1;
        aim(&mut w, seat, slot, x, 0.);
        let mut found = false;
        for _ in 0..60 {
            let t = w.tick();
            go(&mut w, 1);
            if let Some(z) =
                w.s.zones
                    .iter()
                    .find(|v| v.owner == owner && v.radius == radius)
            {
                assert!(z.until >= t + ms(duration));
                if slot == Slot::E && seat == 0 {
                    assert!(z.center.x < x);
                }
                let deadline = z.until;
                let center = z.center;
                let dt = deadline - w.tick() + 1;
                go(&mut w, dt);
                assert!(
                    !w.s.zones
                        .iter()
                        .any(|z| z.owner == owner && z.center == center && z.until == deadline)
                );
                found = true;
                break;
            }
        }
        assert!(found, "{seat} {slot:?}");
    }
}
#[test]
fn cast_and_impact_reveals_start_at_the_correct_event() {
    for (seat, slot, cast, duration) in [
        (1, Slot::R, true, 1000),
        (6, Slot::R, true, 2500),
        (5, Slot::E, false, 1000),
        (8, Slot::R, false, 1500),
    ] {
        let mut w = game();
        let actor = at_pos(&mut w, seat, 0., 0.);
        let enemy = at_pos(&mut w, if seat < 5 { 5 } else { 0 }, 250., 0.);
        let side = Team::of(seat).side();
        if cast {
            targeted(&mut w, seat, slot, enemy);
            assert_eq!(
                w.effects(Team::of(seat), &w.s.units[enemy], None).revealed,
                ms(duration)
            );
        } else {
            aim(&mut w, seat, slot, 150., 0.);
            assert_eq!(w.s.units[enemy].revealed_until[side], 0);
            let hit = (0..60)
                .find_map(|_| {
                    let t = w.tick();
                    go(&mut w, 1);
                    w.trace()
                        .iter()
                        .any(|e| e.source == actor && e.target == enemy)
                        .then_some(t)
                })
                .unwrap();
            assert_eq!(
                w.s.units[enemy].revealed_until[side],
                hit + ms(duration),
                "{seat}"
            );
        }
        assert_eq!(w.s.units[enemy].revealed_until[1 - side], 0);
    }
}
#[test]
fn haste_ghost_and_counter_bonus_are_limited_to_their_owner_and_window() {
    let mut w = game();
    let caster = at_pos(&mut w, 3, 0., 0.);
    let base = w.s.units[caster].raw_speed(0);
    aim(&mut w, 3, Slot::W, 100., 0.);
    let start = w.s.units[caster].raw_speed(0);
    assert!(start > base);
    go(&mut w, ms(1000));
    let half = w.s.units[caster].raw_speed(w.tick());
    assert!(half > base && half < start);
    go(&mut w, ms(1000) + 1);
    assert_eq!(w.s.units[caster].raw_speed(w.tick()), base);
    let mut w = game();
    let id = at_pos(&mut w, 6, 0., 0.);
    aim(&mut w, 6, Slot::Q, 200., 0.);
    assert_eq!(w.s.units[id].ghost, ms(1000));
    let mut w = game();
    let owner = at_pos(&mut w, 7, 0., 0.);
    let target = at_pos(&mut w, 0, 120., 0.);
    let before = w.s.units[owner].attack_speed;
    basic(&mut w, owner, target);
    basic(&mut w, owner, target);
    assert_eq!(w.s.units[owner].attack_speed, before);
    basic(&mut w, owner, target);
    assert!(w.s.units[owner].attack_speed > before);
    go(&mut w, sec(4) + 1);
    assert_eq!(w.s.units[owner].attack_speed, before);
}
#[test]
fn last_hit_refunds_are_independent_and_dash_knockup_has_one_deadline() {
    for kill in [true, false] {
        let mut w = game();
        let owner = at_pos(&mut w, 6, 0., 0.);
        let victim = at_pos(&mut w, 0, 150., 0.);
        w.s.heroes[6].mana = 500.;
        if kill {
            w.s.units[victim].hp = 1.;
        }
        aim(&mut w, 6, Slot::W, 0., 0.);
        let mana = w.s.heroes[6].mana;
        let ready = w.s.heroes[6].ready[1];
        assert!(mana < 500.);
        let mut hit = Impact::basic(owner, victim, 10.);
        w.enhanced_basic(&mut hit, &mut vec![]);
        w.settle(vec![hit]).unwrap();
        assert_eq!(w.s.heroes[6].mana, if kill { 500. } else { mana });
        assert_eq!(w.s.heroes[6].ready[1], if kill { ready / 2 } else { ready });
    }
    let mut w = game();
    let id = at_pos(&mut w, 7, 0., 0.);
    let v = at_pos(&mut w, 0, 390., 0.);
    aim(&mut w, 7, Slot::Q, 1000., 0.);
    go(&mut w, ms(1250));
    aim(&mut w, 7, Slot::Q, 1000., 0.);
    let when = (0..25)
        .find_map(|_| {
            let t = w.tick();
            go(&mut w, 1);
            w.trace()
                .iter()
                .any(|e| e.source == id && e.target == v)
                .then_some(t)
        })
        .unwrap();
    assert_eq!(w.s.units[v].stunned, when + ms(750));
}
