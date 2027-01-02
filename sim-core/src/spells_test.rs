use crate::{
    combat::{DamageType, Impact},
    *,
};
fn game() -> World {
    game_with_config(Config::combat_fixture(27))
}
fn game_with_config(cfg: Config) -> World {
    let mut w = World::new(Route::new(1, 1), cfg).unwrap();
    for i in 0..SEATS {
        let h = &mut w.s.heroes[i];
        h.rank = [1; 4];
        h.level = 11;
        h.skill_points = 0;
        w.refresh_stats(i);
        let h = &mut w.s.heroes[i];
        h.mana = 2000.;
        h.max_mana = 2000.;
        let u = &mut w.s.units[h.id];
        u.hp = 5000.;
        u.max_hp = 5000.;
        if i != 4 {
            u.armor = 0.;
        }
        u.mr = 0.;
        u.pos = Point::new(3500., -3500. + 150. * i as f64);
        u.previous = u.pos;
    }
    w.rebuild_index();
    w
}
fn at_pos(w: &mut World, i: u8, x: f64, y: f64) -> EntityId {
    let id = w.actor(i);
    let u = &mut w.s.units[id];
    u.pos = Point::new(x, y);
    u.previous = u.pos;
    w.rebuild_index();
    id
}
fn point(w: &mut World, seat: u8, slot: Slot, x: f64, y: f64) -> Result<(), Reject> {
    w.cast(seat as usize, slot, Point::new(x, y), None)
}
fn aim(w: &mut World, seat: u8, slot: Slot, x: f64, y: f64) {
    point(w, seat, slot, x, y).unwrap();
}
fn targeted(w: &mut World, seat: u8, slot: Slot, target: EntityId) {
    w.cast(seat as usize, slot, w.s.units[target].pos, Some(target))
        .unwrap()
}
fn go(w: &mut World, t: u32) {
    assert_eq!(w.step_ticks(t), Ok(t))
}
fn basic(w: &mut World, a: EntityId, b: EntityId) {
    w.settle(vec![Impact::basic(a, b, 10.)]).unwrap()
}
#[test]
fn typed_catalog_covers_registered_champions_and_passive_slot_blocked() {
    let mut w = game();
    for (i, champ) in Champion::ALL.iter().enumerate() {
        assert!(w.rules.passive(*champ).name.len() >= 3);
        for slot in Slot::ALL {
            assert!(w.rules.spell(*champ, slot).is_some(), "{i} {slot:?}")
        }
    }
    assert_eq!(point(&mut w, 7, Slot::W, 0., 0.), Err(Reject::Unavailable));
    assert!(!w.observe(7).unwrap().me.actions.cast[1])
}
#[test]
fn fan_policy_is_separate_from_blocking_and_damage_school() {
    // Reuse the fan on a different champion via the private catalog. Disabling
    // OncePerCast changes the number of hits, never the number of blocked arrows.
    for once in [true, false] {
        let mut w = game();
        let mut table = read_catalog(PACK).unwrap();
        let ashe = table.kits.iter().position(|k| k.key == "ashe").unwrap();
        let lux = table.kits.iter().position(|k| k.key == "lux").unwrap();
        let mut data = serde_json::to_value(&table.kits[ashe].spells[2]).unwrap();
        data["effects"][0]["basic_effects"][0]["Damage"]["damage_type"] =
            serde_json::json!("Magic");
        if !once {
            data["effects"].as_array_mut().unwrap().last_mut().unwrap()["basic_effects"][0]["SendProjectile"]
                ["once_per_cast"] = serde_json::json!(false);
        }
        table.kits[lux].spells[1] = serde_json::from_value(data).unwrap();
        crate::duels::install_test_catalog(&mut w, table);
        at_pos(&mut w, 8, 0., 0.);
        let front = at_pos(&mut w, 0, 200., 0.);
        let back = at_pos(&mut w, 1, 450., 0.);
        w.s.units[front].radius = 110.;
        w.s.units[front].mr = 100.;
        w.rebuild_index();
        aim(&mut w, 8, Slot::Q, 1000., 0.);
        go(&mut w, 55);
        // Read resolved damage: the hero can regenerate between impact and observation.
        let damage: Vec<_> = w
            .observe(8)
            .unwrap()
            .events
            .into_iter()
            .filter(|e| e.kind == EventKind::Hit && e.target == Some(front))
            .map(|e| e.value)
            .collect();
        assert_eq!(damage, vec![30.; if once { 1 } else { 7 }]);
        assert_eq!(w.s.units[back].hp, 5000.);
        assert!(w.s.cast_hits.is_empty());
        assert!(w.s.magic.flights.is_empty());
    }
}

#[test]
fn restricted_hit_policy_does_not_silently_clamp_other_skill_types() {
    for (champ, slot) in [("morgana", Slot::W), ("lux", Slot::W), ("ashe", Slot::Q)] {
        let mut table = read_catalog(PACK).unwrap();
        let kit = table.kits.iter_mut().find(|k| k.key == champ).unwrap();
        let spell = &mut kit.spells[slot.index() + 1];
        if let Some(p) = spell.projectile_mut() {
            p.once_per_cast = true;
        } else {
            let mut rule: EffectDefinition =
                serde_json::from_value(serde_json::to_value(&spell.effects[0]).unwrap()).unwrap();
            rule.key = "duplicate_launch".into();
            rule.triggers = vec![Trigger::OnRelease];
            rule.target = definitions::Recipient::Owner;
            rule.timing = Timing::Once;
            rule.basic_effects = vec![BasicEffect::SendProjectile(ProjectileSpec {
                owner_lockout: None,
                return_path: None,
                once_per_cast: true,
                ..Default::default()
            })];
            spell.effects.push(rule);
        }
        assert!(!table.valid());
    }
    for count in [1., 7.5, 257.] {
        let mut table = read_catalog(PACK).unwrap();
        let kit = table.kits.iter_mut().find(|k| k.key == "ashe").unwrap();
        kit.spells[2].stats.insert("count".into(), vec![count]);
        assert!(!table.valid());
    }
}

#[test]
fn blocked_first_contact_consumes_the_cast_without_double_procs() {
    let mut w = game();
    let source = w.actor(0);
    let target = w.actor(5);
    let mut hit = Impact::spell(source, target, 100., DamageType::Magic);
    hit.window = Some(hit_history::Window::cast(1));
    hit.stun = 30;
    w.s.units[target].block_until = 60;
    w.settle(vec![hit, hit]).unwrap();
    assert_eq!(w.trace().len(), 1);
    assert!(w.trace()[0].blocked);
    assert_eq!(w.s.units[target].stunned, 0);
    assert_eq!(w.s.units[target].hp, 5000.);
}

#[test]
fn once_per_cast_is_opt_in_for_a_returning_projectile() {
    let mut w = game();
    let mut table = read_catalog(PACK).unwrap();
    let ahri = table.kits.iter_mut().find(|k| k.key == "ahri").unwrap();
    ahri.spells[1].projectile_mut().unwrap().once_per_cast = true;
    crate::duels::install_test_catalog(&mut w, table);
    at_pos(&mut w, 3, 0., 0.);
    let foe = at_pos(&mut w, 5, 440., 0.);
    aim(&mut w, 3, Slot::Q, 1100., 0.);
    go(&mut w, ms(780));
    assert!(!w.s.cast_hits.is_empty());
    go(&mut w, 80);
    let hits = w
        .observe(3)
        .unwrap()
        .events
        .into_iter()
        .filter(|e| e.kind == EventKind::Hit && e.target == Some(foe))
        .count();
    assert_eq!(hits, 1);
    assert!(w.s.cast_hits.is_empty());
}

#[test]
fn cast_history_survives_a_snapshot_and_expires_after_the_last_missile() {
    let mut w = game();
    at_pos(&mut w, 0, 0., 0.);
    let target = at_pos(&mut w, 5, 200., 0.);
    let other = at_pos(&mut w, 6, 200., 350.);
    w.s.cast_id = 2;
    let inv = w.invocation(
        0,
        state::CastState {
            target_life: None,
            precast_stacks: 0,
            slot: Slot::W,
            point: Point::new(1000., 0.),
            target: None,
            finish: 0,
            cast: 1,
            rank: 1,
        },
    );
    // Two targets, two distinct casts, one duplicate arriving several ticks later.
    w.launch(inv, None, 60.);
    w.launch(
        crate::spellbook::Invocation {
            pos: Point::new(0., 350.),
            ..inv
        },
        None,
        60.,
    );
    w.launch(crate::spellbook::Invocation { cast: 2, ..inv }, None, 60.);
    w.launch(
        crate::spellbook::Invocation {
            pos: Point::new(-500., 0.),
            ..inv
        },
        None,
        60.,
    );
    go(&mut w, 6);
    assert_eq!(w.s.shots.len(), 1);
    assert!(!w.s.cast_hits.is_empty());
    let saved = w.snapshot().unwrap();
    w = World::restore(w.route(), &saved).unwrap();
    go(&mut w, 20);
    assert!(w.s.cast_hits.is_empty());
    assert!(w.s.magic.flights.is_empty());
    let view = w.observe(0).unwrap();
    let count = |id| {
        view.events
            .iter()
            .filter(|e| e.target == Some(id) && e.kind == EventKind::Hit)
            .count()
    };
    assert_eq!(count(target), 2);
    assert_eq!(count(other), 1);
}

#[test]
fn cast_history_uses_full_handles_and_stable_order() {
    let mut w = game();
    let a = w.actor(0);
    let b = w.actor(5);
    let mut late = Impact::spell(a, b, 200., DamageType::True);
    late.window = Some(hit_history::Window::cast(1));
    let first = Impact {
        damage: 55.,
        ..late
    };
    // Two claims with no time priority: insertion order cannot choose a winner.
    let mut reversed = w.clone();
    reversed.settle(vec![first, late]).unwrap();
    w.settle(vec![late, first]).unwrap();
    assert_eq!(w.trace(), reversed.trace());
    assert_eq!(w.s.units[b].hp, 4945.);
    let key = hit_history::HitKey {
        window: hit_history::Window::cast(1),
        source: a,
        target: b,
        life: w.s.units[b].life,
    };
    assert!(!w.s.cast_hits.claim(key));
    assert!(w.s.cast_hits.claim(hit_history::HitKey {
        target: EntityId {
            generation: b.generation + 1,
            ..b
        },
        ..key
    }));
    assert!(w.s.cast_hits.claim(hit_history::HitKey {
        life: key.life + 1,
        ..key
    }));
}

#[test]
fn lux_binding_stops_after_two_and_passive_consumes() {
    let mut w = game();
    let lux = at_pos(&mut w, 8, 0., 0.);
    let a = at_pos(&mut w, 0, 350., 0.);
    let b = at_pos(&mut w, 1, 630., 0.);
    let c = at_pos(&mut w, 2, 940., 0.);
    aim(&mut w, 8, Slot::Q, 1000., 0.);
    go(&mut w, ms(1500));
    assert!(w.s.units[a].root > w.tick() && w.s.units[b].root > w.tick());
    assert_eq!(w.s.units[c].hp, 5000.);
    let hp = w.s.units[a].hp;
    basic(&mut w, lux, a);
    assert!((hp - w.s.units[a].hp - 140.).abs() < 1e-6);
    let next = w.s.units[a].hp;
    basic(&mut w, lux, a);
    assert_eq!(next - w.s.units[a].hp, 10.);
}
#[test]
fn lux_wand_crosses_ally_twice() {
    let mut w = game();
    let lux = at_pos(&mut w, 8, 0., 0.);
    let ally = at_pos(&mut w, 9, 450., 0.);
    aim(&mut w, 8, Slot::W, 600., 0.);
    go(&mut w, ms(660));
    assert_eq!(w.s.units[ally].shield, 40.);
    let mut b = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for g in [&mut w, &mut b] {
        go(g, ms(840));
        assert_eq!(g.s.units[lux].shield, 80.);
        assert_eq!(g.s.units[ally].shield, 80.);
    }
    assert_eq!(w.hash(), b.hash());
    go(&mut w, 160);
    assert_eq!(w.s.units[ally].shield, 0.)
}
#[test]
fn lux_recast_in_flight_and_beam() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    let foe = at_pos(&mut w, 1, 600., 0.);
    aim(&mut w, 8, Slot::E, 600., 0.);
    go(&mut w, ms(250) + 1);
    let mana = w.s.heroes[8].mana;
    aim(&mut w, 8, Slot::E, 600., 0.);
    assert_eq!(mana, w.s.heroes[8].mana);
    go(&mut w, ms(330));
    assert_eq!(w.s.units[foe].hp, 5000.);
    go(&mut w, ms(220));
    assert!(w.s.units[foe].hp < 4950.);
    let before = w.s.units[foe].hp;
    aim(&mut w, 8, Slot::R, 2000., 0.);
    go(&mut w, sec(1) - 1);
    assert!(w.s.units[foe].hp >= before);
    go(&mut w, 2);
    assert!(w.s.units[foe].hp < before - 400.);
    assert!(w.s.units[foe].revealed_until[1] > w.tick());
}
#[test]
fn black_shield_precedes_physical_cc_and_magic_break() {
    let mut w = game();
    let morg = at_pos(&mut w, 9, 0., 0.);
    let v = at_pos(&mut w, 5, 330., 0.);
    let a = at_pos(&mut w, 0, 500., 0.);
    targeted(&mut w, 9, Slot::E, v);
    let mut hit = Impact::spell(a, v, 40., DamageType::Physical);
    hit.stun = 90;
    w.settle(vec![hit]).unwrap();
    assert_eq!(w.s.units[v].hp, 4960.);
    assert_eq!(w.s.units[v].stunned, 0);
    hit.damage_type = DamageType::Magic;
    hit.damage = 130.;
    w.settle(vec![hit]).unwrap();
    assert_eq!(w.s.units[v].hp, 4930.);
    assert_eq!(w.s.units[v].stunned, 0);
    w.settle(vec![hit]).unwrap();
    assert_eq!(w.s.units[v].stunned, 90);
    assert!(w.s.units[morg].alive())
}
#[test]
fn morgana_root_puddle_siphon_and_tether() {
    let mut w = game();
    let id = at_pos(&mut w, 9, 0., 0.);
    let foe = at_pos(&mut w, 1, 340., 0.);
    w.s.units[id].hp = 2000.;
    aim(&mut w, 9, Slot::Q, 700., 0.);
    go(&mut w, 35);
    assert!(w.s.units[foe].root > ms(1650));
    aim(&mut w, 9, Slot::W, 340., 0.);
    let cd = w.s.heroes[9].ready[1];
    go(&mut w, 85);
    assert!(w.s.heroes[9].ready[1] < cd - sec(1));
    assert!(w.s.units[id].hp > 2012.);
    let second = at_pos(&mut w, 2, -420., 0.);
    aim(&mut w, 9, Slot::R, 0., 0.);
    go(&mut w, 25);
    at_pos(&mut w, 2, -900., 0.);
    go(&mut w, sec(1));
    at_pos(&mut w, 2, -300., 0.);
    go(&mut w, ms(2080));
    assert!(w.s.units[foe].stunned > w.tick());
    assert_eq!(w.s.units[second].stunned, 0);
}

#[test]
fn ezreal_flux_priority_and_mystic_cooldown() {
    let mut w = game();
    let ez = at_pos(&mut w, 5, 0., 0.);
    let foe = at_pos(&mut w, 0, 850., 0.);
    let base = w.s.units[ez].attack_speed;
    aim(&mut w, 5, Slot::W, 1100., 0.);
    go(&mut w, 50);
    assert_eq!(w.s.units[foe].hp, 5000.);
    assert!(w.s.units[ez].attack_speed > base);
    let other = at_pos(&mut w, 1, 510., 215.);
    let spent = w.s.heroes[5].mana;
    aim(&mut w, 5, Slot::E, 600., 0.);
    go(&mut w, 35);
    assert_eq!(w.s.units[ez].pos, Point::new(475., 0.));
    assert!(w.s.units[foe].hp <= 4845.);
    assert_eq!(w.s.units[other].hp, 5000.);
    assert!(w.s.heroes[5].mana > spent);
    let e = w.s.heroes[5].ready[2];
    let hp = w.s.units[foe].hp;
    aim(&mut w, 5, Slot::Q, 1200., 0.);
    go(&mut w, 30);
    assert!(w.s.units[foe].hp < hp - 75.);
    assert_eq!(w.s.heroes[5].ready[2], e - ms(1500));
    aim(&mut w, 5, Slot::R, 3000., 0.);
    go(&mut w, 89);
    assert!(w.s.units[foe].hp < hp - 400.);
    go(&mut w, 400);
    assert!(w.s.units[ez].attack_speed < base + 0.001);
}
#[test]
fn ahri_return_is_true_and_charm_forces_walk() {
    let mut w = game();
    at_pos(&mut w, 3, 0., 0.);
    let foe = at_pos(&mut w, 5, 440., 0.);
    w.s.units[foe].mr = 100.;
    aim(&mut w, 3, Slot::Q, 1100., 0.);
    go(&mut w, ms(780));
    let hp = w.s.units[foe].hp;
    assert!(hp < 4985. && hp > 4980.);
    go(&mut w, ms(1130));
    assert!((hp - w.s.units[foe].hp - 35.).abs() < 3.);
    aim(&mut w, 3, Slot::E, 900., 0.);
    go(&mut w, ms(750));
    assert!(w.s.units[foe].stunned > w.tick());
    assert!(w.s.units[foe].pos.x < 430.);
}
#[test]
fn ahri_flames_multidash_and_essence() {
    let mut w = game();
    let caster = at_pos(&mut w, 3, 0., 0.);
    let foe = at_pos(&mut w, 5, 460., 0.);
    aim(&mut w, 3, Slot::W, 0., 0.);
    go(&mut w, 65);
    assert!((5000. - w.s.units[foe].hp - 72.).abs() < 5.);
    aim(&mut w, 3, Slot::R, 700., 0.);
    assert_eq!(point(&mut w, 3, Slot::R, 0., 0.), Err(Reject::Cooldown));
    go(&mut w, 61);
    assert_eq!(w.s.units[caster].pos, Point::new(500., 0.));
    assert!(w.s.units[foe].hp < 4860.);
    let mana = w.s.heroes[3].mana;
    aim(&mut w, 3, Slot::R, 0., 0.);
    assert_eq!(w.s.heroes[3].mana, mana);
    go(&mut w, 61);
    aim(&mut w, 3, Slot::R, 500., 0.);
    go(&mut w, 62);
    assert_eq!(point(&mut w, 3, Slot::R, 0., 0.), Err(Reject::Cooldown));
    w.s.units[caster].hp -= 500.;
    let old = w.s.units[caster].hp;
    w.settle(vec![Impact::basic(caster, foe, 10000.)]).unwrap();
    assert!(w.s.units[caster].hp > old + 100.);
    aim(&mut w, 3, Slot::R, 0., 0.);
}
#[test]
fn leona_last_contact_guard_and_ally_sunlight() {
    let mut w = game();
    let lea = at_pos(&mut w, 4, 0., 0.);
    let a = at_pos(&mut w, 5, 310., 0.);
    let last = at_pos(&mut w, 6, 660., 0.);
    let friend = at_pos(&mut w, 0, -250., 0.);
    aim(&mut w, 4, Slot::E, 900., 0.);
    go(&mut w, ms(770));
    assert_eq!(w.s.units[a].root, 0);
    assert!(w.s.units[last].root > w.tick());
    let hp = w.s.units[a].hp;
    basic(&mut w, lea, a);
    assert_eq!(hp - w.s.units[a].hp, 10.);
    basic(&mut w, friend, a);
    assert_eq!(hp - w.s.units[a].hp, 122.);
    go(&mut w, ms(530));
    assert!(w.s.units[lea].pos.x > 800.);
    let base = w.s.units[lea].armor;
    aim(&mut w, 4, Slot::W, 0., 0.);
    assert!(w.s.units[lea].armor > base);
    let hp = w.s.units[last].hp;
    go(&mut w, sec(3) + 2);
    assert!(w.s.units[last].hp < hp - 12.);
    assert!(w.s.units[lea].armor > base);
    go(&mut w, sec(3) + 1);
    assert_eq!(w.s.units[lea].armor, base);
}
#[test]
fn leona_empower_and_solar_center() {
    let mut w = game();
    let lea = at_pos(&mut w, 4, 0., 0.);
    let foe = at_pos(&mut w, 5, 220., 0.);
    let far = at_pos(&mut w, 6, 480., 0.);
    aim(&mut w, 4, Slot::Q, 0., 0.);
    w.s.units[lea].order = Order::Attack(foe);
    go(&mut w, ms(660));
    w.s.units[lea].order = Order::Idle;
    assert!(w.s.units[foe].stunned > w.tick());
    aim(&mut w, 4, Slot::R, 220., 0.);
    go(&mut w, sec(1));
    assert!(w.s.units[foe].stunned > w.tick());
    assert!(w.s.units[far].slow_until > w.tick());
    assert_eq!(w.s.units[far].stunned, 0);
}

#[test]
fn yi_double_strike_wuju_and_meditation() {
    let mut w = game();
    let yi = at_pos(&mut w, 2, 0., 0.);
    let a = at_pos(&mut w, 5, 200., 0.);
    aim(&mut w, 2, Slot::E, 0., 0.);
    basic(&mut w, yi, a);
    assert_eq!(w.s.units[a].hp, 4970.);
    for _ in 0..3 {
        basic(&mut w, yi, a)
    }
    let hp = w.s.units[a].hp;
    go(&mut w, 16);
    assert!(w.s.units[a].hp < hp - 55.);
    w.s.units[yi].hp = 1800.;
    aim(&mut w, 2, Slot::W, 0., 0.);
    w.settle(vec![Impact::basic(a, yi, 100.)]).unwrap();
    assert_eq!(w.s.units[yi].hp, 1770.);
    let mana = w.s.heroes[2].mana;
    go(&mut w, 61);
    assert!(w.s.units[yi].hp > 1810. && w.s.heroes[2].mana < mana - 90.);
    let cmd = Command {
        route: w.route(),
        seat: 2,
        tick: w.tick(),
        seq: 1,
        kind: CommandKind::Move(Point::new(0., 500.)),
    };
    w.submit(w.seat(2).unwrap(), cmd).unwrap();
    go(&mut w, 2);
    assert!(w.s.units[yi].pos.y > 0.);
}
#[test]
fn yi_alpha_vanish_reappear_and_kill_reduces_cooldown() {
    let mut w = game();
    let yi = at_pos(&mut w, 2, 0., 0.);
    let foe = at_pos(&mut w, 5, 390., 0.);
    let speed = w.s.units[yi].attack_speed;
    aim(&mut w, 2, Slot::R, 0., 0.);
    assert!(w.s.units[yi].attack_speed > speed);
    targeted(&mut w, 2, Slot::Q, foe);
    go(&mut w, ms(330));
    assert_eq!(w.validate_target(5, yi, true), Err(Reject::InvalidTarget));
    let mut other = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for a in [&mut w, &mut other] {
        go(a, ms(830))
    }
    assert_eq!(w.hash(), other.hash());
    let stats = &w.rules.champions[Champion::Ezreal as usize];
    let regen = (stats.hp5 + stats.hp5_up * w.rules.general.growth(11)) / 5.;
    let expected = 5000. - 1.75 * (20. + 0.6 * w.s.units[yi].ad) + regen;
    assert!(
        (w.s.units[foe].hp - expected).abs() < 1e-6,
        "{} vs {}",
        w.s.units[foe].hp,
        expected
    );
    assert!((w.s.units[yi].pos.distance(w.s.units[foe].pos) - 75.).abs() < 1e-6);
    assert_eq!(w.validate_target(5, yi, true), Ok(()));
    let ready = w.s.heroes[2].ready[0];
    w.settle(vec![Impact::basic(yi, foe, 7000.)]).unwrap();
    assert!(w.s.heroes[2].ready[0] < ready / 2)
}
#[test]
fn visible_cast_pose_precedes_darius_hits_and_preserves_fog() {
    for (slot, duration) in [
        (Slot::Q, ms(750)),
        (Slot::E, ms(250)),
        (Slot::R, at(0.3667)),
    ] {
        let mut w = game();
        let caster = at_pos(&mut w, 6, 0., 0.);
        let victim = at_pos(&mut w, 0, 320., 0.);
        if slot == Slot::R {
            targeted(&mut w, 6, slot, victim);
        } else {
            aim(&mut w, 6, slot, 320., 0.);
        }
        let initial = w.s.units[victim].hp;
        let pose = |w: &World| {
            w.observe(0)
                .unwrap()
                .units
                .into_iter()
                .find(|u| u.id == caster)
                .unwrap()
                .cast_pose
        };
        for t in 1..=duration {
            go(&mut w, 1);
            let info = pose(&w).unwrap();
            assert_eq!((info.slot, info.start, info.finish), (slot, 0, duration));
            assert_eq!(info.facing, (slot != Slot::Q).then_some(Point::new(1., 0.)));
            assert_eq!(w.s.units[victim].hp, initial, "early damage at {t}");
            assert!(w.s.units[victim].pushed.is_none());
        }
        go(&mut w, 1);
        assert!(pose(&w).is_none());
        if slot == Slot::E {
            assert!(w.s.units[victim].pushed.is_some());
        } else {
            assert!(w.s.units[victim].hp < initial);
        }
    }
    let mut w = game();
    let d = at_pos(&mut w, 6, 0., 0.);
    at_pos(&mut w, 0, 5000., -5000.);
    aim(&mut w, 6, Slot::Q, 0., 0.);
    go(&mut w, 1);
    assert!(!w.observe(0).unwrap().units.iter().any(|u| u.id == d));
    at_pos(&mut w, 0, 350., 0.);
    let view = w.observe(0).unwrap();
    let cue = view
        .units
        .iter()
        .find(|u| u.id == d)
        .unwrap()
        .cast_pose
        .unwrap();
    assert_eq!((cue.start, cue.finish), (0, ms(750)));
}

#[test]
fn darius_handle_blade_bleed_and_might() {
    let mut w = game();
    let d = at_pos(&mut w, 6, 0., 0.);
    let close = at_pos(&mut w, 0, 120., 0.);
    let far = at_pos(&mut w, 1, 405., 0.);
    w.s.units[d].hp = 2200.;
    let ad = w.s.units[d].ad;
    aim(&mut w, 6, Slot::Q, 0., 0.);
    go(&mut w, 47);
    assert!(w.s.units[d].hp > 2500.);
    assert!(w.s.units[far].hp < w.s.units[close].hp - 70.);
    let before = w.s.units[close].hp;
    go(&mut w, 85);
    assert!(w.s.units[close].hp >= before);
    for _ in 0..4 {
        basic(&mut w, d, far);
    }
    assert!(w.s.units[d].ad > ad + 80.);
    let hp = w.s.units[far].hp;
    go(&mut w, 80);
    assert!(w.s.units[far].hp < hp - 20.);
    go(&mut w, 310);
    assert!((w.s.units[d].ad - ad).abs() < 0.01)
}
#[test]
fn darius_pull_empower_and_execution_recast() {
    let mut w = game();
    let d = at_pos(&mut w, 6, 0., 0.);
    let a = at_pos(&mut w, 0, 480., 0.);
    let b = at_pos(&mut w, 1, 0., 390.);
    aim(&mut w, 6, Slot::E, 800., 0.);
    go(&mut w, ms(710));
    assert!(w.s.units[a].pos.x < 175. && w.s.units[a].slow_until > w.tick());
    assert_eq!(w.s.units[b].pos, Point::new(0., 390.));
    aim(&mut w, 6, Slot::W, 0., 0.);
    w.s.units[d].order = Order::Attack(a);
    go(&mut w, ms(835));
    w.s.units[d].order = Order::Idle;
    assert!(w.s.units[a].slow >= 0.9 && w.s.units[a].hp < 4860.);
    w.s.units[a].hp = 110.;
    targeted(&mut w, 6, Slot::R, a);
    go(&mut w, 50);
    assert!(!w.s.units[a].alive());
    let mana = w.s.heroes[6].mana;
    targeted(&mut w, 6, Slot::R, b);
    assert_eq!(w.s.heroes[6].mana, mana);
}
#[test]
fn vi_charge_contact_three_hits_and_armor() {
    let mut w = game();
    let vi = at_pos(&mut w, 7, 0., 0.);
    let foe = at_pos(&mut w, 0, 590., 0.);
    let farther = at_pos(&mut w, 1, 900., 0.);
    let mana = w.s.heroes[7].mana;
    let speed = w.s.units[vi].attack_speed;
    aim(&mut w, 7, Slot::Q, 1200., 0.);
    go(&mut w, 75);
    assert_eq!(w.s.units[vi].pos, Point::ZERO);
    aim(&mut w, 7, Slot::Q, 1200., 0.);
    go(&mut w, 28);
    assert!(w.s.heroes[7].mana >= mana - 50.);
    assert!(w.s.units[foe].hp <= 4902. && w.s.units[foe].stunned > w.tick());
    assert_eq!(w.s.units[farther].hp, 5000.);
    assert!(w.s.units[vi].shield > 0. && w.s.units[vi].pos.x < 590.);
    basic(&mut w, vi, foe);
    basic(&mut w, vi, foe);
    assert_eq!(w.s.units[foe].shred, 0.2);
    assert!(w.s.units[vi].attack_speed > speed && w.s.units[foe].hp < 4730.);
}
#[test]
fn vi_cone_charges_and_ultimate() {
    let mut w = game();
    let vi = at_pos(&mut w, 7, 0., 0.);
    let primary = at_pos(&mut w, 0, 165., 0.);
    let secondary = at_pos(&mut w, 1, 450., 20.);
    let behind = at_pos(&mut w, 2, -260., 0.);
    w.s.heroes[7].e_charges = 2;
    aim(&mut w, 7, Slot::E, 0., 0.);
    w.s.units[vi].order = Order::Attack(primary);
    go(&mut w, 35);
    assert!(w.s.units[secondary].hp < 4900. && w.s.units[primary].hp < 4900.);
    assert_eq!(w.s.units[behind].hp, 5000.);
    assert_eq!(w.s.heroes[7].e_charges, 1);
    w.s.units[vi].order = Order::Idle;
    at_pos(&mut w, 1, 750., 15.);
    let hp = w.s.units[secondary].hp;
    targeted(&mut w, 7, Slot::R, secondary);
    go(&mut w, 65);
    assert!(w.s.units[vi].pos.x > 400.);
    assert!(w.s.units[primary].pos.y.abs() > 160.);
    assert!(w.s.units[secondary].stunned > w.tick());
    go(&mut w, 50);
    assert!(w.s.units[secondary].hp < hp - 130.)
}

#[test]
fn darius_execution_window_and_maximum_rank() {
    for rank in [1, 3] {
        let mut w = game();
        at_pos(&mut w, 6, 0., 0.);
        let a = at_pos(&mut w, 0, 260., 0.);
        let b = at_pos(&mut w, 1, 300., 250.);
        w.s.heroes[6].rank[3] = rank;
        w.s.units[a].hp = 40.;
        targeted(&mut w, 6, Slot::R, a);
        go(&mut w, 24);
        assert!(!w.s.units[a].alive());
        go(&mut w, 1210);
        let cost = w.s.heroes[6].mana;
        let p = w.s.units[b].pos;
        let result = w.cast(6, Slot::R, p, Some(b));
        if rank == 3 {
            assert_eq!(result, Ok(()));
            assert_eq!(cost, w.s.heroes[6].mana)
        } else {
            assert_eq!(result, Err(Reject::Cooldown))
        }
    }
}
#[test]
fn vi_expire_charge_partial_refund() {
    let mut w = game();
    let vi = at_pos(&mut w, 7, 0., 0.);
    let start = w.s.heroes[7].mana;
    aim(&mut w, 7, Slot::Q, 900., 0.);
    go(&mut w, sec(4) + 2);
    assert!(w.s.heroes[7].mana >= start - 25.);
    assert!(w.s.heroes[7].ready[0] >= sec(16));
    assert_eq!(w.s.units[vi].pos, Point::ZERO)
}

// The same command, resource and replay checks run for every published slot.
// Tests for individual effects above cover the champion-specific outcomes.
#[test]
fn every_rank_checks_input_resource_release_and_replay() {
    let mut active = 0;
    let mut passive = 0;
    let mut paid = 0;
    for champ in Champion::ALL {
        // Preserve the original lane fixtures. New picks can reuse a seat.
        let i = DEFAULT_ROSTER
            .iter()
            .position(|&pick| pick == champ)
            .unwrap_or(0);
        let mut cfg = Config::fixture(27);
        cfg.roster[i] = champ;
        let seat = i as u8;
        for slot in Slot::ALL {
            let k = slot.index();
            let last = if slot == Slot::R { 3 } else { 5 };
            for rank in 1..=last {
                let mut w = game_with_config(cfg);
                let caster = at_pos(&mut w, seat, 0., 0.);
                let foe = at_pos(&mut w, (seat + 5) % 10, 220., 0.);
                let ally = at_pos(&mut w, seat / 5 * 5 + (seat + 1) % 5, 220., 100.);
                let h = &mut w.s.heroes[i];
                h.level = 18;
                h.rank[k] = rank;
                if champ == Champion::Ashe {
                    h.focus = 4;
                    h.focus_decay_ms = 10000
                }
                if matches!(champ, Champion::Ashe | Champion::Vi) {
                    h.e_charges = 2;
                }
                let key = format!("{champ:?} {slot:?} rank {rank}");
                let def = w.rules.spell(champ, slot).unwrap();
                let toggle = def.toggle;
                let (aim, delay, cost) = (
                    def.aim(),
                    at(def.cast),
                    def.active_cost(0, rank) + def.cost.per_second * DT,
                );
                let target = match aim {
                    Aim::Enemy | Aim::Any => Some(foe),
                    Aim::Ally => Some(ally),
                    _ => None,
                };
                let point = Point::new(220., 0.);
                let op = |p| CommandKind::Cast {
                    slot,
                    point: p,
                    target,
                };
                let ticket = state::Ticket {
                    kind: op(point),
                    tick: 0,
                    seq: 1,
                    epoch: 1,
                    seat,
                };
                let permit = w.seat(seat).unwrap();
                let route = w.route();
                for bad in [f64::NAN, f64::INFINITY, HALF + 1.] {
                    let initial = w.hash();
                    let cmd = Command {
                        route,
                        seat,
                        tick: 0,
                        seq: 1,
                        kind: op(Point::new(bad, 0.)),
                    };
                    assert_eq!(
                        w.submit(permit, cmd).unwrap_err(),
                        Reject::InvalidPoint,
                        "{key}"
                    );
                    assert_eq!(initial, w.hash(), "{key}");
                }
                for (case, err) in [
                    (0, Reject::Unlearned),
                    (1, Reject::Disabled),
                    (2, Reject::Dead),
                ] {
                    let mut g = w.clone();
                    match case {
                        0 => g.s.heroes[i].rank[k] = 0,
                        1 => g.s.units[caster].silence = 1,
                        _ => g.s.units[caster].hp = 0.,
                    }
                    let initial = g.hash();
                    assert_eq!(g.apply(ticket), Err(err), "{key}");
                    assert_eq!(g.hash(), initial, "failed cast changed state {key}");
                }
                if aim == Aim::Passive {
                    passive += 1;
                    let initial = w.hash();
                    assert_eq!(w.apply(ticket), Err(Reject::Unavailable), "{key}");
                    assert_eq!(initial, w.hash());
                    continue;
                }
                active += 1;
                if cost > 0. {
                    paid += 1;
                    let mut g = w.clone();
                    g.s.heroes[i].mana = cost - 0.01;
                    let before = g.hash();
                    assert_eq!(g.apply(ticket), Err(Reject::NoResource), "{key}");
                    assert_eq!(before, g.hash(), "{key}");
                }
                if aim == Aim::Direction {
                    assert_eq!(
                        w.cast(i, slot, Point::ZERO, None),
                        Err(Reject::InvalidPoint),
                        "{key}"
                    );
                }
                if let Some(id) = target {
                    assert_eq!(
                        w.cast(i, slot, point, None),
                        Err(Reject::InvalidTarget),
                        "{key}"
                    );
                    let mut g = w.clone();
                    g.s.units[id].pos = Point::new(6000., 0.);
                    assert_eq!(
                        g.cast(i, slot, point, target),
                        Err(Reject::OutOfRange),
                        "{key}"
                    );
                }
                // Make rank available on the following tick. Lack of resources
                // and cooldown must not partially commit a failed cast.
                w.s.heroes[i].ready[k] = 1;
                w.s.heroes[i].mana = cost;
                let before = w.hash();
                assert_eq!(w.apply(ticket), Err(Reject::Cooldown), "{key}");
                assert_eq!(before, w.hash(), "{key}");
                w.submit(
                    permit,
                    Command {
                        route,
                        seat,
                        tick: 1,
                        seq: 1,
                        kind: op(point),
                    },
                )
                .unwrap();
                let mut restored =
                    World::restore(Route::new(135, 2), &w.snapshot().unwrap()).unwrap();
                restored.s.units.reverse_rows();
                restored.rebuild_index();
                let mut log = TraceLog::new(&w).unwrap();
                let mut proof = TraceLog::new(&restored).unwrap();
                for t in 0..=delay + 90 {
                    go(&mut w, 1);
                    go(&mut restored, 1);
                    log.capture(&w).unwrap();
                    proof.capture(&restored).unwrap();
                    if toggle && t == 1 + delay {
                        assert_eq!(
                            w.s.heroes[i].runtime.toggle.map(|inv| inv.key.slot),
                            Some(slot),
                            "{key}"
                        );
                        assert_eq!(
                            w.s.magic
                                .areas
                                .iter()
                                .filter(|a| a.spell.owner == caster && a.spell.key.slot == slot)
                                .count(),
                            1,
                            "{key}"
                        );
                    }
                    if t == 1 {
                        let frame = w.observe(seat).unwrap();
                        assert!(
                            frame.events.iter().any(|e| e.kind == EventKind::Applied
                                && e.seq == Some(1)
                                && e.tick == 1),
                            "{key} {:?}",
                            frame.events
                        );
                        assert!(
                            frame.me.mana >= 0. && frame.me.mana <= 2.,
                            "{key} {:?}",
                            frame.me.mana
                        );
                    }
                }
                assert_eq!(log.report(), proof.report(), "{key}");
                assert_eq!(w.hash(), restored.hash(), "{key}");
                assert!(w.valid(), "{key}");
                let events = w.observe(seat).unwrap().events;
                let launches = events
                    .iter()
                    .filter(|e| {
                        matches!(e.kind,EventKind::Release(s)|EventKind::Channel(s) if s==slot)
                            && e.source == Some(caster)
                    })
                    .collect::<Vec<_>>();
                if toggle {
                    // OnToggleOn creates the attached area without a second OnRelease.
                    assert!(launches.is_empty(), "{key} {events:?}");
                    continue;
                }
                assert_eq!(launches.len(), 1, "{key} {events:?}");
                assert_eq!(launches[0].tick, 1 + delay, "{key}");
            }
        }
    }
    assert_eq!(active + passive, Champion::COUNT * (5 + 5 + 5 + 3));
    assert!(active >= 175 && passive >= 5);
    assert!(paid >= 100);
}

// Only the private QA catalog changes. Confirm that an extra supported effect
// needs neither a new command shape nor a new per-champion handler.
#[test]
fn a_composed_projectile_uses_the_existing_command_and_event_schema() {
    let mut catalog = read_catalog(PACK).unwrap();
    let stun = catalog
        .kits
        .iter()
        .find(|k| k.key == "leona")
        .unwrap()
        .spells[1]
        .control_rule(ControlKind::Stun)
        .duration_ms;
    let kit = catalog.kits.iter().position(|k| k.key == "lux").unwrap();
    let mut row = serde_json::to_value(&catalog.kits[kit].spells[1]).unwrap();
    let mut control = row["effects"][1].clone();
    control["key"] = serde_json::json!("extra_stun");
    control["duration_ms"] = serde_json::json!(0);
    control["basic_effects"][0]["Control"]["kind"] = serde_json::json!("Stun");
    row["effects"].as_array_mut().unwrap().push(control);
    catalog.kits[kit].spells[1] = serde_json::from_value(row.clone()).unwrap();
    assert!(!catalog.valid(), "stun must specify its duration");
    row["effects"].as_array_mut().unwrap().last_mut().unwrap()["duration_ms"] =
        serde_json::json!(stun);
    catalog.kits[kit].spells[1] = serde_json::from_value(row).unwrap();
    let mut w = game();
    let caster = at_pos(&mut w, 8, 0., 0.);
    let first = at_pos(&mut w, 0, 360., 0.);
    let other = at_pos(&mut w, 1, 600., 0.);
    let behind = at_pos(&mut w, 2, 830., 0.);
    let order: CommandKind = serde_json::from_value(serde_json::json!({
        "Cast":{"slot":"Q","point":{"x":1200.,"y":0.},"target":null}
    }))
    .unwrap();
    let mut original = w.clone();
    crate::duels::install_test_catalog(&mut w, catalog);
    let mut replay = w.clone();
    replay.s.units.reverse_rows();
    replay.rebuild_index();
    for g in [&mut w, &mut replay, &mut original] {
        let command = Command {
            seat: 8,
            tick: 0,
            seq: 1,
            kind: order,
            route: g.route(),
        };
        g.submit(g.seat(8).unwrap(), command).unwrap();
        go(g, ms(966));
        let events = g.observe(8).unwrap().events;
        assert_eq!(
            events
                .iter()
                .filter(|e| e.kind == EventKind::Release(Slot::Q) && e.source == Some(caster))
                .count(),
            1
        );
        assert_eq!(g.s.units[behind].hp, 5000.);
        for id in [first, other] {
            assert!(g.s.units[id].root > g.tick());
        }
    }
    assert_eq!(w.hash(), replay.hash());
    for id in [first, other] {
        assert_eq!(original.s.units[id].stunned, 0);
        assert!(w.s.units[id].stunned > w.tick());
        assert_eq!(w.s.units[id].root - w.s.units[id].stunned, sec(2) - sec(1));
        assert_eq!(w.s.units[id].hp, original.s.units[id].hp);
    }
    go(&mut w, ms(1166));
    assert!(w.s.units[first].stunned <= w.tick());
    assert!(w.s.units[first].root > w.tick());
}

mod cadence;
mod flat;
mod interaction_audit;
mod p1_area;
mod p1_bindings;
mod p1_composition;
mod p1_cooldowns;
mod p1_phases;
mod p1_reactions;
mod p2_effects;
mod p33;
mod p3_candidates;
mod p3_contracts;
mod p3_cooldown;
mod p3_e;
mod p3_p;
mod p3_q;
mod p3_r;
mod p3_sight;
mod p3_w;
mod shared_stacks;
mod single_match;
mod skill_review;
mod system_graph;
mod v3_dispatch;
mod v3_examples;
mod v3_interception;
mod v3_reserve;
mod v3_scenarios;
mod v3_schema;
mod v3_support;
mod v3_tick;
