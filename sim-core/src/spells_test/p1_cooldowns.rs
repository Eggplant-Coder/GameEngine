//! P1.1b. Freeze gameplay deadlines before changing their ownership.
use super::*;
use crate::graph::System;

fn mystic_shot() -> World {
    let mut w = game();
    go(&mut w, 100);
    at_pos(&mut w, 5, 0., 0.);
    at_pos(&mut w, 0, 470., 0.);
    aim(&mut w, 5, Slot::Q, 1100., 0.);
    w
}

#[test]
fn c01_c07_flat_refund_stays_in_qwer_and_the_deadline_is_inclusive() {
    let mut w = mystic_shot();
    let h = &mut w.s.heroes[5];
    assert_eq!(h.ready[0], 267);
    h.ready[1..].copy_from_slice(&[250, 310, 450]);
    h.gear.ready.insert(3153, 420);
    h.gear.blade_ready = 413;
    h.buffs.flash_ready = 421;
    h.buffs.smite_ready = 422;
    h.buffs.ward_ready = 423;
    h.passive_until = 424;
    go(&mut w, 30);
    let h = &w.s.heroes[5];
    assert_eq!(h.ready, [221, 204, 264, 404]);
    assert_eq!((h.gear.ready[&3153], h.gear.blade_ready), (420, 413));
    assert_eq!(
        (
            h.buffs.flash_ready,
            h.buffs.smite_ready,
            h.buffs.ward_ready,
            h.passive_until
        ),
        (421, 422, 423, 424)
    );
    go(&mut w, 90);
    assert_eq!(point(&mut w, 5, Slot::Q, 1100., 0.), Err(Reject::Cooldown));
    go(&mut w, 1);
    assert_eq!(w.tick(), 221);
    aim(&mut w, 5, Slot::Q, 1100., 0.);
}

#[test]
fn c02_refund_is_taken_from_remaining_ticks_or_from_hasted_total() {
    let mut w = game();
    let a = at_pos(&mut w, 2, 0., 0.);
    let b = at_pos(&mut w, 5, 180., 0.);
    go(&mut w, 11);
    w.s.heroes[2].ready = [111, 112, 8, 500];
    w.settle(vec![Impact::spell(a, b, 8000., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.heroes[2].ready, [41, 42, 8, 500]);

    let mut w = game();
    at_pos(&mut w, 9, 0., 0.);
    at_pos(&mut w, 0, 520., 0.);
    w.s.heroes[9].items[0] = 3071;
    w.refresh_stats(9);
    aim(&mut w, 9, Slot::W, -600., 0.);
    go(&mut w, 12);
    assert_eq!(w.s.heroes[9].runtime.puddle_cooldown, sec(10));
    aim(&mut w, 9, Slot::Q, 700., 0.);
    go(&mut w, 28);
    assert_eq!(w.s.heroes[9].ready[1], sec(10) - 15);
}

#[test]
fn c03_c09_recast_uses_its_own_interval_across_observations_and_restore() {
    let mut w = game();
    at_pos(&mut w, 3, 0., 0.);
    aim(&mut w, 3, Slot::R, 300., 0.);
    let original = w.s.heroes[3].ready[3];
    go(&mut w, ms(1000) - 1);
    let before = w.hash();
    for _ in 0..4 {
        assert_eq!(w.observe(0).unwrap().ally_ultimate_ready & (1 << 3), 0);
    }
    assert_eq!(w.hash(), before);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for current in [&mut w, &mut copy] {
        go(current, 1);
        assert_ne!(
            current.observe(0).unwrap().ally_ultimate_ready & (1 << 3),
            0
        );
        current.essence(3, true);
        current.essence(3, true);
        let h = &current.s.heroes[3];
        assert_eq!(h.ready[3], original);
        assert_eq!(h.runtime.recast_ready, ms(1000));
        assert_eq!(h.runtime.recast_until, sec(15));
        assert_eq!(h.runtime.recasts, 3);
        go(current, sec(15) - ms(1000));
        current.essence(3, true);
        assert_eq!(
            current.observe(0).unwrap().ally_ultimate_ready & (1 << 3),
            0
        );
        assert_eq!(current.s.heroes[3].runtime.recast_until, sec(15));
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn c04_absolute_recharge_phase_and_short_lock_are_independent() {
    let mut stock = state::SpellStock::default();
    assert_eq!(stock.consume(0, 2, 500, 3), 3);
    assert_eq!(stock.consume(3, 2, 500, 3), 16);
    assert!(!stock.available(15, 2));
    let bytes = bincode::serialize(&stock).unwrap();
    let mut copy: state::SpellStock = bincode::deserialize(&bytes).unwrap();
    for current in [&mut stock, &mut copy] {
        assert!(current.available(16, 2));
        assert_eq!(current.consume(16, 2, 500, 3), 31);
        assert_eq!(current.consume(31, 2, 500, 20), 51);
    }
}

#[test]
fn c06_spin_starts_full_cooldown_at_end_and_charge_moves_its_deadline_once() {
    let mut w = game();
    aim(&mut w, 1, Slot::E, 0., 0.);
    let spin = w.s.heroes[1].spin.as_ref().unwrap();
    let end = w.rules.spin_recast_tick(spin);
    let cd = spin.cooldown;
    go(&mut w, end);
    aim(&mut w, 1, Slot::E, 0., 0.);
    go(&mut w, 2);
    assert_eq!(w.s.heroes[1].ready[2], end + cd);
    for interrupt in [true, false] {
        let mut w = game();
        let id = at_pos(&mut w, 7, 0., 0.);
        aim(&mut w, 7, Slot::Q, 500., 0.);
        let cd = w.s.heroes[7].ready[0];
        let when = if interrupt { 10 } else { ms(4000) };
        go(&mut w, when);
        if interrupt {
            w.s.units[id].silence = when + 3;
        }
        go(&mut w, 2);
        assert!(w.s.heroes[7].runtime.phase.is_none());
        assert_eq!(
            w.s.heroes[7].ready[0],
            when + if interrupt { sec(3) } else { cd }
        );
    }
}

#[test]
fn c08_same_tick_contact_cannot_retry_an_earlier_rejected_command() {
    let mut w = mystic_shot();
    let mut probe = w.clone();
    while probe.s.heroes[5].ready[0] == 267 && probe.tick() < 140 {
        go(&mut probe, 1);
    }
    let contact = probe.tick() - 1;
    assert_eq!(probe.s.heroes[5].ready[0], 221);
    go(&mut w, contact - 100);
    w.s.heroes[5].ready[1] = contact + 1;
    // Q also procs the passive and refreshes stats. Compare mana at the
    // same boundary in a control run with the very same Q contact.
    let mut control = w.clone();
    w.submit(
        w.seat(5).unwrap(),
        Command {
            route: w.route(),
            seat: 5,
            tick: contact,
            seq: 1,
            kind: CommandKind::Cast {
                slot: Slot::W,
                point: Point::new(1100., 0.),
                target: None,
            },
        },
    )
    .unwrap();
    go(&mut control, 1);
    go(&mut w, 1);
    let replies: Vec<_> = w
        .observe(5)
        .unwrap()
        .events
        .into_iter()
        .filter(|e| e.seq == Some(1))
        .map(|e| e.kind)
        .collect();
    assert_eq!(replies, [EventKind::Rejected(Reject::Cooldown)]);
    assert_eq!(w.s.heroes[5].ready[1], contact);
    assert!(w.s.heroes[5].cast.is_none());
    assert_eq!(w.s.heroes[5].mana, control.s.heroes[5].mana);
}

#[test]
fn c07_companion_energy_keeps_its_original_phase_through_a_spell() {
    let mut w = game();
    let (amount, _, interval) = w.rules.items[&1101]
        .effect(Trigger::OnRegenPulse)
        .recharge();
    let limit = w.rules.jungle.progress_rule().evolve;
    go(&mut w, ms(interval) - 1);
    let g = &mut w.s.heroes[5].gear;
    g.jungle = 1101;
    g.treats = limit;
    g.embers = 0;
    at_pos(&mut w, 5, 0., 0.);
    aim(&mut w, 5, Slot::Q, 1100., 0.);
    go(&mut w, 1);
    assert_eq!(w.s.heroes[5].gear.embers, 0);
    go(&mut w, 1);
    assert_eq!(w.s.heroes[5].gear.embers, amount);
}

#[test]
fn c09_projectile_from_a_previous_life_damages_but_cannot_refund_after_respawn() {
    let mut w = mystic_shot();
    go(&mut w, 10);
    assert_eq!(w.s.shots.len(), 1);
    let (owner, target) = (w.actor(5), w.actor(0));
    let life = w.s.units[owner].life;
    w.settle(vec![Impact::spell(target, owner, 10000., DamageType::True)])
        .unwrap();
    assert!(!w.s.units[owner].alive());
    // Move only the respawn deadline to exercise a still airborne spell.
    w.s.heroes[5].respawn_tick = w.tick() + 1;
    go(&mut w, 2);
    assert_eq!(w.s.units[owner].life, life + 1);
    let hp = w.s.units[target].hp;
    let before = w.s.heroes[5].ready;
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for current in [&mut w, &mut copy] {
        let mut original_life = None;
        for _ in 0..20 {
            go(current, 1);
            for hit in current
                .trace()
                .iter()
                .filter(|e| e.source == owner && e.target == target)
            {
                original_life = hit.context.unwrap().source_life;
            }
        }
        assert!(current.s.units[target].hp < hp);
        assert_eq!(current.s.heroes[5].ready, before);
        assert_eq!(original_life, Some(life));
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn c09_old_ground_pulse_does_not_reduce_a_new_lifes_cooldown() {
    let mut w = game();
    let owner = at_pos(&mut w, 9, 0., 0.);
    let enemy = at_pos(&mut w, 0, 450., 0.);
    aim(&mut w, 9, Slot::W, 450., 0.);
    go(&mut w, 12);
    assert_eq!(w.s.magic.areas.len(), 1);
    w.settle(vec![Impact::spell(enemy, owner, 10000., DamageType::True)])
        .unwrap();
    w.s.heroes[9].respawn_tick = w.tick() + 1;
    go(&mut w, 2);
    // Give the new life its own cooldown and captured refund basis. Otherwise
    // the reset runtime's zero basis would hide an accidental refund.
    let pos = w.s.units[owner].pos;
    w.s.heroes[9].ready[1] = w.tick();
    aim(&mut w, 9, Slot::W, pos.x, pos.y);
    let hp = w.s.units[enemy].hp;
    let deadline = w.s.heroes[9].ready[1];
    go(&mut w, ms(500));
    assert!(w.s.units[enemy].hp < hp);
    assert_eq!(w.s.heroes[9].ready[1], deadline);
}

#[test]
fn c09_pending_contact_keeps_the_cast_life_and_rejects_a_future_owner() {
    let mut w = game();
    let owner = w.actor(5);
    let target = w.actor(0);
    let mut h = Impact::spell(owner, target, 10., DamageType::Physical);
    h.cast_life = Some(w.s.units[owner].life);
    w.s.magic.immediate.push(h);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    assert_eq!(copy.s.magic.immediate[0].cast_life, h.cast_life);
    copy.s.magic.immediate[0].cast_life = Some(w.s.units[owner].life + 1);
    assert!(matches!(
        World::restore(copy.route(), &copy.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
}

#[test]
fn c10_wrong_destination_is_refused_before_an_effect_is_applied() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 8, Slot::E, 400., 0.);
    go(&mut w, 28);
    let mut msg = *w
        .dispatch
        .delivered
        .iter()
        .find(|m| m.destination == System::Effect)
        .unwrap();
    w.dispatch.begin();
    msg.tick = w.tick();
    msg.destination = System::Spell;
    assert!(msg.valid_target(&w));
    let before = w.hash();
    w.dispatch.post(msg);
    assert_eq!(
        w.flush_ops(msg.stage, &mut Vec::new()),
        Err(Reject::InvalidConfig)
    );
    assert_eq!(w.hash(), before);
}

#[test]
fn c10_compiler_routes_spell_and_item_timers_to_their_owners() {
    let catalog = read_catalog(PACK).unwrap();
    let reserve: Vec<crate::catalog::Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    let spells = catalog
        .kits
        .iter()
        .chain(&reserve)
        .flat_map(|k| &k.spells)
        .flat_map(|s| &s.effects);
    let items = catalog
        .items
        .iter()
        .flat_map(|i| &i.effects)
        .chain(&catalog.jungle.companion_effects);
    let mut routed = 0;
    for e in spells.chain(items) {
        for op in &e.basic_effects {
            let owner = match op {
                BasicEffect::UpdateCounter(c) if c.pulse.is_some() => System::Item,
                BasicEffect::ExtendDuration { scope: None, .. } => {
                    assert_eq!(op.system(), System::Effect);
                    continue;
                }
                BasicEffect::ExtendDuration { scope: Some(_), .. }
                | BasicEffect::CooldownRefund { .. }
                | BasicEffect::RestartCooldown { .. }
                | BasicEffect::GrantRecast { .. } => System::Spell,
                _ => continue,
            };
            assert_eq!(op.system(), owner, "{}", e.key);
            routed += 1;
        }
    }
    assert_eq!(routed, 16);
    assert_eq!(Trigger::OnCooldownReady.owner(), System::Spell);
}
