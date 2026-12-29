use super::v3_scenarios::scene;
use super::*;

fn input(w: &mut World, seat: u8, kind: CommandKind) -> Result<(), Reject> {
    w.apply(state::Ticket {
        seat,
        kind,
        epoch: w.s.epoch[seat as usize],
        tick: w.tick(),
        seq: 1,
    })
}
#[test]
fn channel_and_charge_do_not_send_a_release_at_start() {
    for (mut w, seat, slot) in [
        (scene(Champion::Gragas), 0, Slot::W),
        (game(), 2, Slot::W),
        (game(), 7, Slot::Q),
    ] {
        aim(&mut w, seat, slot, 450., 0.);
        let frame = w.observe(seat).unwrap();
        assert!(
            !frame
                .events
                .iter()
                .any(|e| e.kind == EventKind::Release(slot))
        );
        assert!(!w.dispatch.entries.contains(&Trigger::OnRelease));
        assert!(w.dispatch.entries.contains(&Trigger::OnChannel));
    }
}
#[test]
fn missed_hook_cannot_move_or_prequeue_an_attack_then_unlocks() {
    let mut w = scene(Champion::Blitzcrank);
    let other = at_pos(&mut w, 5, 0., 800.);
    aim(&mut w, 0, Slot::Q, 1100., 0.);
    go(&mut w, 10);
    assert!(!w.actions(0).attack && !w.actions(0).locomotion);
    assert_eq!(
        input(&mut w, 0, CommandKind::Move(Point::new(100., 0.))),
        Err(Reject::Disabled)
    );
    assert_eq!(
        input(&mut w, 0, CommandKind::Attack(other)),
        Err(Reject::Disabled)
    );
    go(&mut w, 40);
    assert_eq!(w.s.units[w.actor(0)].pos, Point::ZERO);
    assert!(w.actions(0).attack && w.actions(0).locomotion);
}
#[test]
fn hook_hands_off_at_contact_not_at_end_of_stun() {
    let mut w = scene(Champion::Blitzcrank);
    let target = at_pos(&mut w, 5, 530., 0.);
    aim(&mut w, 0, Slot::Q, 1100., 0.);
    assert_eq!(w.s.heroes[0].cast.unwrap().finish, ms(250));
    let mut hit = None;
    for _ in 0..30 {
        assert!(!w.actions(0).locomotion);
        let t = w.tick();
        go(&mut w, 1);
        if w.trace().iter().any(|h| h.target == target) {
            hit = Some(t);
            break;
        }
    }
    let end = hit.unwrap() + ms(250);
    while w.tick() < end {
        assert!(!w.actions(0).locomotion);
        go(&mut w, 1)
    }
    assert!(w.actions(0).locomotion);
    assert!(w.s.units[target].stunned > w.tick());
}
#[test]
fn gragas_cannot_attack_while_drinking_and_only_completes_once() {
    let mut w = scene(Champion::Gragas);
    let enemy = at_pos(&mut w, 5, 130., 0.);
    aim(&mut w, 0, Slot::W, 0., 0.);
    assert!(!w.actions(0).attack);
    assert_eq!(
        input(&mut w, 0, CommandKind::Attack(enemy)),
        Err(Reject::Disabled)
    );
    go(&mut w, ms(750));
    assert!(w.s.heroes[0].runtime.empowered.is_none());
    go(&mut w, 1);
    assert!(w.s.heroes[0].runtime.empowered.is_some());
    assert_eq!(
        w.dispatch
            .entries
            .iter()
            .filter(|x| **x == Trigger::OnChannelComplete)
            .count(),
        1
    );
    go(&mut w, 1);
    assert!(!w.dispatch.entries.contains(&Trigger::OnChannelComplete));
}
#[test]
fn rejected_summoner_does_not_cancel_meditation() {
    let mut w = game();
    aim(&mut w, 2, Slot::W, 0., 0.);
    w.s.heroes[2].buffs.flash_ready = 100;
    assert!(input(&mut w, 2, CommandKind::Flash(Point::new(100., 0.))).is_err());
    assert!(w.s.heroes[2].runtime.phase.is_some());
}
#[test]
fn first_draft_has_a_phase_instead_of_a_channel_action() {
    let k = super::v3_scenarios::submitted(Champion::Gragas);
    let val = serde_json::to_value(&k.spells[2]).unwrap();
    assert_eq!(val["channel"]["duration_ms"], 750);
    assert!(!val["effects"].as_array().unwrap().iter().any(|e| {
        e["triggers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == "OnRelease")
    }));
}

#[test]
fn arbitration_is_exclusive_for_both_auto_release_modes_and_each_default() {
    use phases::{Finish::*, Outcome::*};
    let mut s = read_catalog(PACK)
        .unwrap()
        .kits
        .into_iter()
        .find(|k| k.key == "vi")
        .unwrap()
        .spells[1]
        .clone();
    let c = s.charge.as_mut().unwrap();
    assert_eq!(c.decide(true, true, true), Some((Interrupted, Cancel)));
    assert_eq!(c.decide(false, true, true), Some((Timeout, Cancel)));
    assert_eq!(c.decide(false, false, true), Some((Manual, Release)));
    assert_eq!(c.decide(false, false, false), None);
    c.on_timeout = Release;
    assert_eq!(c.decide(true, true, true), Some((Interrupted, Cancel)));
    assert_eq!(c.decide(false, true, true), Some((Timeout, Release)));
    c.on_interrupt = Release;
    assert_eq!(c.decide(true, true, true), Some((Interrupted, Release)));
}
#[test]
fn charge_auto_release_is_a_single_impact_route_and_survives_restore() {
    for cut in [true, false] {
        let mut c = read_catalog(PACK).unwrap();
        let q = &mut c.kits.iter_mut().find(|k| k.key == "vi").unwrap().spells[1];
        let cfg = q.charge.as_mut().unwrap();
        cfg.on_interrupt = phases::Outcome::Release;
        cfg.on_timeout = phases::Outcome::Release;
        let mut w = game();
        crate::duels::install_test_catalog(&mut w, c);
        let id = at_pos(&mut w, 7, 0., 0.);
        aim(&mut w, 7, Slot::Q, 700., 0.);
        go(&mut w, if cut { 10 } else { ms(4000) });
        if cut {
            w.s.units[id].silence = w.tick() + 5;
        }
        let mut copy =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for v in [&mut w, &mut copy] {
            let t = v.tick();
            go(v, 1);
            let events = v.observe(7).unwrap().events;
            assert_eq!(
                events
                    .iter()
                    .filter(|e| e.tick == t && e.kind == EventKind::Release(Slot::Q))
                    .count(),
                1
            );
            assert_eq!(
                events
                    .iter()
                    .filter(|e| e.tick == t && e.kind == EventKind::Interrupted)
                    .count(),
                usize::from(cut)
            );
            assert!(v.s.heroes[7].runtime.phase.is_none());
            go(v, 1);
            assert!(!v.dispatch.entries.contains(&Trigger::OnRelease));
        }
        assert_eq!(w.hash(), copy.hash());
    }
}
#[test]
fn malformed_phase_and_release_aliases_rejected() {
    let mut a = super::v3_scenarios::submitted(Champion::Gragas).spells[2].clone();
    assert!(a.validate_phases().is_ok());
    a.effects[0].triggers.push(Trigger::OnRelease);
    assert!(a.validate_phases().unwrap_err().contains("triggers[1]"));
    a.effects[0].triggers.pop();
    a.channel
        .as_mut()
        .unwrap()
        .cancel_on
        .push(parameters::Action::Attack);
    assert!(a.validate_phases().is_err());
    a.channel = None;
    assert!(a.validate_phases().is_err());
    let mut c = read_catalog(PACK).unwrap();
    let vi = &mut c.kits.iter_mut().find(|k| k.key == "vi").unwrap().spells[1];
    vi.charge.as_mut().unwrap().max_hold_ms = 1;
    assert!(!vi.valid("vi", 1));
}
#[test]
fn identical_hook_locks_are_isolated_and_cancellation_never_grants_a_tail() {
    let mut w = scene(Champion::Blitzcrank);
    aim(&mut w, 0, Slot::Q, 1100., 0.);
    go(&mut w, 10);
    let f = w.s.magic.flights.iter().next().unwrap().0;
    let mut inv = w.s.magic.flights[f].spell;
    w.s.cast_id += 1;
    inv.cast = w.s.cast_id;
    w.launch(inv, None, inv.power(&w.rules));
    assert_eq!(w.s.heroes[0].runtime.locks.len(), 2);
    let mut r = World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
    for v in [&mut w, &mut r] {
        v.cancel_flight(f).unwrap();
        go(v, 1);
        assert_eq!(v.s.heroes[0].runtime.locks.len(), 1);
        assert!(!v.actions(0).locomotion);
        let id = v.s.magic.flights.iter().next().unwrap().0;
        v.cancel_flight(id).unwrap();
        go(v, 1);
        assert!(v.actions(0).locomotion);
    }
    assert_eq!(r.hash(), w.hash());
}

#[test]
fn phase_without_entry_and_channel_with_foreign_recast_are_not_publishable() {
    let mut d = super::v3_scenarios::submitted(Champion::Gragas).spells[2].clone();
    d.effects.retain(|e| !e.listens(Trigger::OnChannel));
    assert!(d.validate_phases().is_err());
    let mut w = read_catalog(PACK).unwrap();
    let r = w.kits.iter().find(|k| k.key == "ahri").unwrap().spells[4].recast;
    let yii = &mut w
        .kits
        .iter_mut()
        .find(|k| k.key == "masteryi")
        .unwrap()
        .spells[2];
    yii.recast = r;
    assert!(yii.validate_phases().is_err());
}

// F18 uses the requested two/four-shot budgets and actual projectile launch
// code. It supplies no champion kit, projectile parameters or gameplay timing.
#[test]
fn sustained_recasts_distinguish_emissions_from_completion_and_retries() {
    for fired in [2u8, 4] {
        let mut w = game();
        let seat = 8;
        at_pos(&mut w, seat, 0., 0.);
        aim(&mut w, seat, Slot::Q, 1000., 0.);
        let c = w.s.heroes[seat as usize].cast.take().unwrap();
        let inv = w.invocation(seat as usize, c);
        let mut clock = phase_runtime::RecastClock::default();
        for n in 1..=fired {
            let tick = u32::from(n);
            for _ in 0..2 {
                if clock.claim(n, tick, 4, 1, tick + 1) {
                    w.launch(inv, None, inv.power(&w.rules));
                }
            }
            clock = bincode::deserialize(&bincode::serialize(&clock).unwrap()).unwrap();
        }
        assert!(!clock.claim(fired + 1, 10, 4, 1, 10));
        if fired == 4 {
            assert!(!clock.claim(5, 5, 4, 1, 10));
        }
        assert_eq!(w.s.magic.flights.len(), usize::from(fired));
        assert!(!w.dispatch.entries.contains(&Trigger::OnRelease));
    }
}
#[test]
fn interrupted_and_completed_phases_do_not_share_or_relaunch_a_followup() {
    let mut k = super::v3_scenarios::submitted(Champion::Gragas).spells[2].clone();
    k.effects[0].from = Some(k.effects[1].key.clone());
    assert!(k.validate_phases().is_err());
    let mut w = scene(Champion::Gragas);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, ms(750));
    let id = w.actor(0);
    w.s.units[id].stunned = w.tick() + 2;
    go(&mut w, 1);
    assert!(w.s.heroes[0].runtime.phase.is_none());
    assert!(w.s.heroes[0].runtime.empowered.is_none());
    assert!(w.dispatch.entries.contains(&Trigger::OnInterrupted));
    assert!(!w.dispatch.entries.contains(&Trigger::OnRelease));
    assert!(!w.dispatch.entries.contains(&Trigger::OnChannelComplete));
}
