use super::v3_scenarios::scene;
use super::*;

#[test]
fn counter_strike_counts_only_dodges_and_detonates_once_on_either_exit() {
    for manual in [false, true] {
        let mut w = scene(Champion::Jax);
        let id = w.actor(0);
        let enemy = at_pos(&mut w, 5, 180., 0.);
        w.s.units[enemy].mr = 0.;
        let hp = w.s.units[id].hp;
        aim(&mut w, 0, Slot::E, 0., 0.);
        assert_eq!(point(&mut w, 0, Slot::E, 0., 0.), Err(Reject::Cooldown));
        for _ in 0..7 {
            basic(&mut w, enemy, id);
        }
        assert_eq!(w.s.units[id].hp, hp);
        let hp2 = w.s.units[enemy].hp;
        let time = if manual { ms(1000) } else { ms(2000) };
        go(&mut w, time);
        if manual {
            aim(&mut w, 0, Slot::E, 0., 0.)
        }
        let mut copy =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for world in [&mut w, &mut copy] {
            go(world, 2);
            let victim = &world.s.units[enemy];
            assert!((hp2 - victim.hp - 2. * (40. + victim.max_hp * 0.04)).abs() < 1e-6);
            assert!(victim.stunned > time);
            assert_eq!(
                world
                    .observe(0)
                    .unwrap()
                    .events
                    .iter()
                    .filter(|e| e.kind == EventKind::Hit && e.source == Some(id))
                    .count(),
                1
            );
        }
        assert_eq!(w.hash(), copy.hash());
    }
}
#[test]
fn guard_samples_real_source_at_resolution_and_does_not_turn_into_a_dodge() {
    let mut w = scene(Champion::XinZhao);
    let owner = w.actor(0);
    let enemy = at_pos(&mut w, 5, 900., 0.);
    let hp = w.s.units[owner].hp;
    aim(&mut w, 0, Slot::R, 300., 0.);
    go(&mut w, ms(350) + 1);
    let mut h = Impact::spell(enemy, owner, 150., DamageType::True);
    h.origin = Some(Point::ZERO);
    w.settle(vec![h]).unwrap();
    assert_eq!(w.s.units[owner].hp, hp);
    at_pos(&mut w, 5, 300., 0.);
    h.origin = Some(Point::new(900., 0.));
    w.settle(vec![h]).unwrap();
    assert_eq!(w.s.units[owner].hp, hp - 150.);
    at_pos(&mut w, 5, 900., 0.);
    go(&mut w, sec(4) + 1);
    let hp = w.s.units[owner].hp;
    w.settle(vec![h]).unwrap();
    assert_eq!(w.s.units[owner].hp, hp - 150.);
}
#[test]
fn damage_prevention_does_not_block_hit_from_a_turret() {
    let mut w = scene(Champion::XinZhao);
    let owner = w.actor(0);
    aim(&mut w, 0, Slot::R, 300., 0.);
    go(&mut w, ms(350) + 1);
    let t = w.s.units.insert(state::Unit::blank(
        Kind::Turret,
        Team::Red,
        Point::new(900., 0.),
        998,
    ));
    let hp = w.s.units[owner].hp;
    w.settle(vec![Impact::spell(t, owner, 120., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.units[owner].hp, hp - 120.);
}
#[test]
fn resourced_unit_only_pays_on_valid_copy_and_no_return_means_no_buff() {
    let mut w = scene(Champion::Soraka);
    let owner = w.actor(0);
    let ally = at_pos(&mut w, 1, 180., 0.);
    w.s.units[ally].hp -= 400.;
    let mana = w.s.heroes[0].mana;
    let hp = w.s.units[owner].hp;
    targeted(&mut w, 0, Slot::W, ally);
    assert_eq!(w.s.heroes[0].mana, mana - 40.);
    assert!((hp - w.s.units[owner].hp - w.s.units[owner].max_hp * 0.10).abs() < 1e-6);
    assert!(w.s.heroes[1].runtime.rejuvenation.is_none());
}

#[test]
fn one_return_can_be_copied_to_an_ally_without_granting_the_caster_an_early_discount() {
    let mut w = scene(Champion::Soraka);
    let source = w.actor(0);
    let ally = at_pos(&mut w, 1, 120., 0.);
    let victim = at_pos(&mut w, 5, 380., 0.);
    let another = at_pos(&mut w, 8, 400., 0.);
    w.s.units[ally].hp -= 500.;
    aim(&mut w, 0, Slot::Q, 390., 0.);
    for _ in 0..ms(1500) {
        go(&mut w, 1);
        if w.s.heroes[0].runtime.returning.is_some() {
            break;
        }
    }
    assert!(w.s.units[victim].hp > 0. && w.s.units[another].hp > 0.);
    let pending = w.s.heroes[0].runtime.returning.unwrap();
    assert!(w.s.heroes[0].runtime.rejuvenation.is_none());
    let hp = w.s.units[source].hp;
    targeted(&mut w, 0, Slot::W, ally);
    assert!((hp - w.s.units[source].hp - w.s.units[source].max_hp * 0.1).abs() < 1e-6);
    let heal = w.s.units[ally].hp;
    assert_eq!(
        w.s.heroes[1].runtime.rejuvenation.unwrap().source.cast,
        pending.cast
    );
    w.finish_return(pending, true);
    assert!(w.s.heroes[0].runtime.rejuvenation.is_none());
    w.finish_return(pending, false);
    assert!(w.s.heroes[0].runtime.rejuvenation.is_none());
    go(&mut w, ms(2500) + 1);
    assert!(w.s.units[ally].hp > heal + 50.);
    assert!(w.s.heroes[1].runtime.rejuvenation.is_none());
}
#[test]
fn dodge_excludes_towers_and_area_reduction_does_not_charge_a_counter() {
    let mut w = scene(Champion::Jax);
    let owner = w.actor(0);
    let enemy = w.actor(5);
    let tower = w.s.units.insert(state::Unit::blank(
        Kind::Turret,
        Team::Red,
        Point::new(350., 0.),
        941,
    ));
    w.s.units[owner].mr = 0.;
    let hp = w.s.units[owner].hp;
    aim(&mut w, 0, Slot::E, 0., 0.);
    let mut splash = Impact::spell(enemy, owner, 100., DamageType::Magic);
    splash.area = true;
    w.settle(vec![Impact::basic(tower, owner, 20.), splash])
        .unwrap();
    assert!(w.s.units[owner].hp < hp - 75.);
    assert_eq!(w.s.heroes[0].runtime.defense.unwrap().count, 0);
    assert!(
        w.trace()
            .iter()
            .any(|x| x.source == enemy && (x.loss - 75.).abs() < 1e-6)
    );
}

#[test]
fn eligible_on_hit_ability_can_be_dodged_without_refund() {
    let mut w = scene(Champion::Jax);
    let victim = w.actor(0);
    let enemy = at_pos(&mut w, 5, 490., 0.);
    w.s.heroes[5].rank[0] = 1;
    let hp = w.s.units[victim].hp;
    aim(&mut w, 0, Slot::E, 0., 0.);
    aim(&mut w, 5, Slot::Q, -300., 0.);
    let before = w.s.heroes[5].ready;
    go(&mut w, 25);
    assert_eq!(w.s.heroes[5].ready, before);
    assert!(w.s.units[enemy].alive());
    assert_eq!(w.s.units[victim].hp, hp);
    assert_eq!(w.s.heroes[0].runtime.defense.unwrap().count, 1);
}
#[test]
fn charge_strikes_refund_only_other_spells_and_control_on_the_third() {
    let mut w = scene(Champion::XinZhao);
    let owner = w.actor(0);
    let enemy = at_pos(&mut w, 5, 105., 0.);
    w.s.units[enemy].hp = 5000.;
    w.s.units[enemy].max_hp = 5000.;
    w.s.heroes[0].ready = [0, 500, 600, 700];
    aim(&mut w, 0, Slot::Q, 0., 0.);
    let first = w
        .rules
        .spell(Champion::XinZhao, Slot::Q)
        .unwrap()
        .cooldown(1);
    for n in 1..=3 {
        let mut h = Impact::basic(owner, enemy, 10.);
        w.enhanced_basic(&mut h, &mut vec![]);
        w.settle(vec![h]).unwrap();
        let ready = w.s.heroes[0].ready;
        assert_eq!(ready[0], if n == 3 { first } else { 0 });
        assert_eq!(ready[1], 500 - n * ms(1000));
        assert_eq!(w.s.units[enemy].stunned > 0, n == 3);
    }
    assert!(w.s.heroes[0].runtime.empowered.is_none());
}
#[test]
fn farthest_challenge_is_per_owner_and_changes_allowed_dash_range() {
    let mut w = scene(Champion::XinZhao);
    let near = at_pos(&mut w, 5, 180., 0.);
    let far = at_pos(&mut w, 6, 875., 0.);
    aim(&mut w, 0, Slot::W, 980., 0.);
    go(&mut w, 26);
    let p = Point::new(940., 0.);
    at_pos(&mut w, 5, p.x, p.y);
    at_pos(&mut w, 6, p.x, p.y);
    assert_eq!(w.cast(0, Slot::E, p, Some(near)), Err(Reject::OutOfRange));
    assert_eq!(w.cast(0, Slot::E, p, Some(far)), Ok(()));
    assert!(w.s.heroes[0].runtime.dash.is_some());
}
#[test]
fn stacks_are_read_before_blink_and_damage_is_capped_by_the_authored_counter() {
    let mut w = scene(Champion::Kassadin);
    let v = at_pos(&mut w, 5, 275., 0.);
    w.s.units[v].max_hp = 8000.;
    w.s.units[v].hp = 8000.;
    w.s.units[v].mr = 0.;
    for i in 0..=5u8 {
        w.s.heroes[0].mana = w.s.heroes[0].max_mana;
        w.s.heroes[0].ready[3] = w.tick();
        let mana = w.s.heroes[0].mana;

        aim(&mut w, 0, Slot::R, 240., 0.);
        go(&mut w, ms(250) + 1);
        let expected = 80. + 0.02 * mana + f64::from(i.min(4)) * (35. + 0.01 * mana);
        // HP can regenerate between releases. Check the accepted damage, not a multi-tick HP delta.
        let mut impacts = w
            .trace()
            .iter()
            .filter(|e| e.target == v && e.source == w.actor(0));
        assert!((impacts.next().unwrap().loss - expected).abs() < 1e-6);
        assert!(impacts.next().is_none());
        assert_eq!(w.s.heroes[0].runtime.stacks, (i + 1).min(4));
    }
}

#[test]
fn indirect_source_and_exact_radius_and_generation_are_sampled_at_impact() {
    let mut w = scene(Champion::XinZhao);
    let id = w.actor(0);
    let enemy = at_pos(&mut w, 5, 890., 0.);
    let pet = w.s.units.insert(state::Unit::blank(
        Kind::Melee,
        Team::Red,
        Point::new(150., 0.),
        995,
    ));
    w.s.units[pet].owner = Some(enemy);
    aim(&mut w, 0, Slot::R, 300., 0.);
    go(&mut w, ms(350) + 1);
    let hp = w.s.units[id].hp;
    let from_pet = Impact::spell(pet, id, 100., DamageType::True);
    w.settle(vec![from_pet]).unwrap();
    assert_eq!(w.s.units[id].hp, hp);
    at_pos(&mut w, 5, 450., 0.);
    w.settle(vec![from_pet]).unwrap();
    assert_eq!(w.s.units[id].hp, hp - 100. * w.rules.lane.attack_multiplier);
}
#[test]
fn one_valid_return_grants_twelve_pulses_then_stops_even_after_restore() {
    let mut w = scene(Champion::Soraka);
    let id = w.actor(0);
    at_pos(&mut w, 5, 390., 0.);
    aim(&mut w, 0, Slot::Q, 390., 0.);
    for _ in 0..ms(1500) {
        go(&mut w, 1);
        if w.s.heroes[0].runtime.rejuvenation.is_some() {
            break;
        }
    }
    assert!(w.s.heroes[0].runtime.rejuvenation.is_some());
    w.s.units[id].hp -= 300.;
    // Compare with the same unit without the effect, to remove native regeneration.
    let mut base =
        World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
    base.s.heroes[0].runtime.rejuvenation = None;
    let start = w.tick();
    for pulse in 1..=12 {
        let dt = start + ms(200 * pulse) + 1 - w.tick();
        go(&mut w, dt);
        go(&mut base, dt);
        if pulse == 8 {
            w = World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        }
        assert_eq!(
            u32::from(w.s.heroes[0].runtime.rejuvenation.unwrap().next),
            pulse
        );
    }
    assert!((w.s.units[id].hp - base.s.units[id].hp - 60.).abs() < 1e-6);
    go(&mut w, 5);
    assert!(w.s.heroes[0].runtime.rejuvenation.is_none());
}

#[test]
fn expiry_and_manual_exit_cannot_duplicate_or_restart_a_counterattack() {
    let mut w = scene(Champion::Jax);
    let enemy = at_pos(&mut w, 5, 110., 0.);
    aim(&mut w, 0, Slot::E, 0., 0.);
    go(&mut w, ms(2000));
    assert_eq!(point(&mut w, 0, Slot::E, 0., 0.), Err(Reject::Cooldown));
    go(&mut w, 1);
    assert_eq!(w.trace().iter().filter(|e| e.target == enemy).count(), 1);
    assert!(w.s.heroes[0].runtime.defense.is_none());
}
#[test]
fn cast_extension_uses_the_active_binding_and_does_not_create_an_empowerment() {
    for active in [false, true] {
        let mut w = scene(Champion::XinZhao);
        if active {
            aim(&mut w, 0, Slot::Q, 0., 0.);
        }
        let end = w.s.heroes[0].runtime.empowered.map(|x| x.1);
        aim(&mut w, 0, Slot::W, 980., 0.);
        assert_eq!(
            w.s.heroes[0].runtime.empowered.map(|x| x.1),
            end.map(|t| t + ms(500))
        );
    }
}

#[test]
fn basic_contact_replaces_a_challenge_and_its_old_life_is_never_retargeted() {
    let mut w = scene(Champion::XinZhao);
    let id = w.actor(0);
    let a = at_pos(&mut w, 5, 170., 0.);
    let b = at_pos(&mut w, 6, 150., 0.);
    basic(&mut w, id, a);
    assert!(w.has_exclusive_mark(0, a, "Challenged"));
    basic(&mut w, id, b);
    assert!(!w.has_exclusive_mark(0, a, "Challenged") && w.has_exclusive_mark(0, b, "Challenged"));
    w.s.units[b].life += 1;
    assert!(!w.has_exclusive_mark(0, b, "Challenged"));
}
#[test]
fn arrival_attack_speed_extends_only_its_active_source_and_target_loss_cancels_arrival() {
    for lost in [false, true] {
        let mut w = scene(Champion::XinZhao);
        let id = w.actor(0);
        let a = at_pos(&mut w, 5, 590., 0.);
        let base = w.s.units[id].attack_speed;
        targeted(&mut w, 0, Slot::E, a);
        assert!(!w.actions(0).cast[1] && w.actions(0).cast[0] && w.actions(0).cast[3]);
        if lost {
            w.s.units[a].life += 1;
        }
        go(&mut w, 9);
        let end = w.s.heroes[0].runtime.attack_speed_source.map(|s| s.2);
        assert_eq!(end.is_some(), !lost);
        assert_eq!(w.has_exclusive_mark(0, a, "Challenged"), !lost);
        assert_eq!(w.s.units[id].attack_speed > base, !lost);
        aim(&mut w, 0, Slot::W, 1210., 0.);
        assert_eq!(
            w.s.heroes[0].runtime.attack_speed_source.map(|s| s.2),
            end.map(|t| t + ms(500))
        );
    }
}

#[test]
fn multi_attack_cooldown_starts_after_the_last_strike_or_timeout() {
    for timeout in [false, true] {
        let mut w = scene(Champion::XinZhao);
        let id = w.actor(0);
        let enemy = at_pos(&mut w, 5, 150., 0.);
        aim(&mut w, 0, Slot::Q, 0., 0.);
        let cd = w
            .rules
            .spell(Champion::XinZhao, Slot::Q)
            .unwrap()
            .cooldown(1);
        assert_eq!(w.s.heroes[0].ready[0], 0);
        let end = w.s.heroes[0].runtime.empowered.unwrap().1;
        let start = if timeout {
            go(&mut w, end + 1);
            end
        } else {
            go(&mut w, 7);
            for _ in 0..3 {
                let mut a = Impact::basic(id, enemy, 5.);
                w.enhanced_basic(&mut a, &mut vec![]);
            }
            w.tick()
        };
        assert_eq!(w.s.heroes[0].ready[0], start + cd);
    }
}

// Dispatch a sourced arrival in isolation. The draft has no leap speed, so
// this test never constructs a trajectory or claims the whole spell ran.
#[test]
fn arrival_orders_respect_new_input_authority_and_the_selected_life() {
    for case in [
        "valid",
        "move",
        "transfer",
        "hidden",
        "ally",
        "new life",
        "stun",
        "stale caster",
    ] {
        let mut w = scene(Champion::Jax);
        let id = w.actor(0);
        let target = at_pos(&mut w, if case == "ally" { 1 } else { 5 }, 150., 0.);
        let pos = w.s.units[target].pos;
        let before = w.hash();
        assert_eq!(
            w.cast(0, Slot::Q, pos, Some(target)),
            Err(Reject::InvalidConfig)
        );
        assert_eq!(w.hash(), before);
        w.s.cast_id += 1;
        let inv = w.invocation(
            0,
            state::CastState {
                slot: Slot::Q,
                rank: 1,
                cast: w.s.cast_id,
                point: pos,
                target: Some(target),
                target_life: Some(w.s.units[target].life),
                precast_stacks: 0,
                finish: w.tick(),
            },
        );
        let stamp = w.order_stamp(0);
        let hp = w.s.units[target].hp;
        match case {
            "move" => w
                .apply(state::Ticket {
                    tick: w.tick(),
                    epoch: w.s.epoch[0],
                    seq: 1,
                    seat: 0,
                    kind: CommandKind::Move(Point::new(-500., 0.)),
                })
                .unwrap(),
            "transfer" => {
                w.transfer(0).unwrap();
            }
            "hidden" => {
                at_pos(&mut w, 5, 3000., 100.);
            }
            "stun" => w.s.units[id].stunned = w.tick() + 2,
            "new life" => w.s.units[target].life += 1,
            "stale caster" => w.s.units[id].life += 1,
            _ => {}
        }
        let expected = if case == "valid" {
            Order::Attack(target)
        } else {
            w.s.units[id].order
        };
        w.arrival_order(inv, stamp);
        assert_eq!(w.s.units[id].order, expected, "{case}");
        assert_eq!(w.s.units[target].hp, hp);
        assert_eq!(w.trace().len(), 0);
        if case == "valid" {
            assert_ne!(stamp, w.order_stamp(0));
            let after = w.hash();
            w.arrival_order(inv, stamp);
            assert_eq!(after, w.hash());
        }
    }
}
#[test]
fn execute_indicator_is_read_only_and_does_not_remove_absorption() {
    let mut w = scene(Champion::ChoGath);
    let id = w.actor(0);
    let v = at_pos(&mut w, 5, 110., 0.);
    w.s.units[v].hp = 300.;
    w.s.units[v].overheal = 320.;
    let before = w.hash();
    assert_eq!(w.lethal_hint(0, Slot::R, v), Some(true));
    assert_eq!(before, w.hash());
    w.settle(vec![Impact::spell(id, v, 300., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.units[v].hp, 300.);
    w.s.units[v].hp = 301.;
    assert_eq!(w.lethal_hint(0, Slot::R, v), Some(false));
    assert_eq!(w.lethal_hint(0, Slot::Q, v), None);
    at_pos(&mut w, 5, 3000., 0.);
    assert_eq!(w.lethal_hint(0, Slot::R, v), None);
}
