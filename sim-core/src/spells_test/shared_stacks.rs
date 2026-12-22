//! Standard combat settlement, no controller. Two holders and an unequipped ally.
use super::*;
use crate::hit_history::Window;

fn fight() -> World {
    let mut w = game();
    for i in [0, 1] {
        w.s.heroes[i].items[0] = 3071;
    }
    for seat in [5, 9] {
        let id = w.actor(seat);
        w.s.units[id].armor = 100.;
    }
    w
}

fn damage(w: &mut World, hit: Impact) -> f64 {
    let before = w.s.units[hit.target].hp;
    w.settle(vec![hit]).unwrap();
    before - w.s.units[hit.target].hp
}

fn check_armor(w: &mut World, target: EntityId, stacks: u8) {
    let ally = w.actor(3);
    let loss = damage(w, Impact::basic(ally, target, 100.));
    let armor = 100. - 6. * f64::from(stacks);
    assert!(
        (loss - resisted(100., armor)).abs() < 1e-8,
        "stacks {stacks}, damage {loss}"
    );
}

#[test]
fn two_holders_share_one_cap_and_refresh_but_bystanders_only_benefit() {
    let mut w = fight();
    let (a, b, v, other) = (w.actor(0), w.actor(1), w.actor(5), w.actor(9));
    assert_eq!(damage(&mut w, Impact::basic(a, v, 100.)), 50.);
    check_armor(&mut w, v, 1);
    damage(&mut w, Impact::basic(b, v, 100.));
    check_armor(&mut w, v, 2);
    check_armor(&mut w, other, 0);
    for attacker in [b, a, a, b] {
        damage(&mut w, Impact::basic(attacker, v, 10.));
    }
    check_armor(&mut w, v, 5);
    go(&mut w, sec(6) - 1);
    damage(&mut w, Impact::basic(b, v, 10.));
    go(&mut w, sec(6) - 1);
    check_armor(&mut w, v, 5);
    go(&mut w, 1);
    check_armor(&mut w, v, 0);
}

#[test]
fn same_tick_skills_only_limit_stacks_per_holder_and_target() {
    let mut w = fight();
    let (a, b, v, other) = (w.actor(0), w.actor(1), w.actor(5), w.actor(9));
    let strike = |owner, target| Impact::spell(owner, target, 100., DamageType::Physical);
    w.settle(vec![
        strike(a, v),
        strike(b, v),
        strike(a, v),
        strike(a, other),
    ])
    .unwrap();
    assert_eq!(w.trace().len(), 4);
    assert_eq!(w.s.units[v].hp, 4850.);
    check_armor(&mut w, v, 2);
    check_armor(&mut w, other, 1);
    damage(&mut w, strike(a, v));
    check_armor(&mut w, v, 2);
    damage(&mut w, Impact::basic(a, v, 10.));
    check_armor(&mut w, v, 3);
    go(&mut w, 1);
    damage(&mut w, strike(a, v));
    check_armor(&mut w, v, 4);
}

#[test]
fn filtered_contacts_are_not_contributions() {
    let mut w = fight();
    let (a, v) = (w.actor(0), w.actor(5));
    for school in [DamageType::True, DamageType::Magic] {
        damage(&mut w, Impact::spell(a, v, 100., school));
    }
    w.s.units[v].block_until = sec(1);
    damage(&mut w, Impact::basic(a, v, 100.));
    check_armor(&mut w, v, 0);
    let mut hit = Impact::basic(a, v, 100.);
    hit.window = Some(Window::cast(17));
    w.settle(vec![hit, hit]).unwrap();
    check_armor(&mut w, v, 1);
    w.s.units[v].life += 1;
    go(&mut w, 1);
    check_armor(&mut w, v, 0);
}

#[test]
fn bleed_contributes_to_allied_carve_without_triggering_extra_bleed() {
    let mut w = fight();
    w.s.heroes[6].items[0] = 3071;
    w.s.heroes[5].items[0] = 3071;
    let (darius, ally, v) = (w.actor(6), w.actor(5), w.actor(0));
    let observer = w.actor(8);
    w.s.units[v].armor = 100.;
    basic(&mut w, darius, v);
    basic(&mut w, ally, v);
    go(&mut w, 76);
    assert_eq!(w.s.effects.marks_on(v).len(), 1);
    assert_eq!(w.s.effects.marks_on(v)[0].stacks, 1);
    let loss = damage(&mut w, Impact::basic(observer, v, 100.));
    assert!((loss - resisted(100., 82.)).abs() < 1e-8, "damage {loss}");
}

#[test]
fn contributions_replay_with_real_commands_in_both_orders() {
    let mut expected = None;
    for reverse in [false, true] {
        let mut w = fight();
        let v = at_pos(&mut w, 5, 0., 0.);
        at_pos(&mut w, 0, -250., 0.);
        at_pos(&mut w, 1, 145., 0.);
        for seat in if reverse { [1, 0] } else { [0, 1] } {
            let permit = w.seat(seat).unwrap();
            w.submit(
                permit,
                Command {
                    route: w.route(),
                    seat,
                    tick: 0,
                    seq: 1,
                    kind: CommandKind::Attack(v),
                },
            )
            .unwrap();
        }
        // Stop at the first hit so the second attacker refreshes an effect
        // that already exists in the restored world.
        while w.s.units[v].carve_until == 0 && w.tick() < 60 {
            go(&mut w, 1);
        }
        assert_eq!(w.s.units[v].carve_reduction, 0.06);
        if reverse {
            let snap = w.snapshot().unwrap();
            w = World::restore(w.route(), &snap).unwrap();
            w.s.units.reverse_rows();
            w.rebuild_index();
        }
        while w.s.units[v].carve_reduction < 0.12 && w.tick() < 60 {
            go(&mut w, 1);
        }
        assert_eq!(w.s.units[v].carve_reduction, 0.12);
        check_armor(&mut w, v, 2);
        assert_eq!(*expected.get_or_insert_with(|| w.hash()), w.hash());
    }
}

#[test]
fn a_shared_stack_survives_removal_of_its_last_contributor() {
    let mut w = fight();
    let (a, b, v) = (w.actor(0), w.actor(1), w.actor(5));
    basic(&mut w, a, v);
    basic(&mut w, b, v);
    w.s.effects
        .clear(v, &mut w.s.units[v], Status::Carve, Some(b), w.s.tick);
    check_armor(&mut w, v, 2);
    // An explicit target-wide removal must clear both storage and cache.
    w.s.effects
        .clear(v, &mut w.s.units[v], Status::Carve, None, w.s.tick);
    check_armor(&mut w, v, 0);
    basic(&mut w, a, v);
    check_armor(&mut w, v, 1);
    w.s.units[v].carve_reduction = 0.3;
    assert!(matches!(
        World::restore(w.route(), &w.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
}

#[test]
fn shared_scalar_uses_the_same_cap_and_lifetime_outside_carve() {
    let mut w = game();
    let (a, b, v) = (w.actor(0), w.actor(1), w.actor(5));
    let rule = effects::SharedStackRule {
        kind: Status::Reduction,
        limit: 3,
        duration: 20,
        per_stack: 0.125,
    };
    for source in [a, b, a, b] {
        w.s.effects
            .stack_on_target(v, &mut w.s.units[v], source, 0, rule);
    }
    let loss = damage(&mut w, Impact::spell(a, v, 80., DamageType::Magic));
    assert_eq!(loss, 50.);
    go(&mut w, 21);
    assert_eq!(
        damage(&mut w, Impact::spell(a, v, 80., DamageType::Magic)),
        80.
    );
}

#[test]
fn carve_parameters_are_validated_and_used_from_the_catalog() {
    let mut catalog = read_catalog(PACK).unwrap();
    let i = catalog.items.iter().position(|x| x.id == 3071).unwrap();
    let set = |c: &mut Catalog, stacks: u8, duration: u32, strength: f64| {
        let effect = &mut c.items[i].effects[0];
        effect.stacking.as_mut().unwrap().max = stacks;
        effect.duration_ms = duration;
        let BasicEffect::ModifyStat { values, .. } = &mut effect.basic_effects[0] else {
            panic!()
        };
        values[0] = strength;
    };
    for (count, ms, value) in [(0, 6000, 0.06), (5, 0, 0.06), (5, 6000, 0.21)] {
        set(&mut catalog, count, ms, value);
        assert!(!catalog.valid());
    }
    // The JSON decoder rejects non-integral stack limits before validation.
    let mut raw = serde_json::to_value(&catalog.items[i]).unwrap();
    raw["effects"][0]["stacking"]["max"] = serde_json::json!(1.5);
    assert!(serde_json::from_value::<Item>(raw).is_err());
    set(&mut catalog, 2, 1000, 0.1);
    let mut w = fight();
    crate::duels::install_test_catalog(&mut w, catalog);
    let v = w.actor(5);
    for seat in [0, 1, 1] {
        let a = w.actor(seat);
        basic(&mut w, a, v);
    }
    assert_eq!(w.s.units[v].carve_reduction, 0.2);
    assert_eq!(w.s.units[v].carve_until, sec(1));
    go(&mut w, sec(1));
    check_armor(&mut w, v, 0);
}
