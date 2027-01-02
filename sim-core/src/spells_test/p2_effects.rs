//! P2 regressions use the supplied reserve kits, isolated from normal selection.
use super::v3_scenarios::scene;
use super::*;
use crate::spellbook::MarkKind;

fn reload(w: &World) -> Result<World, Reject> {
    World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone())
}

fn bomb() -> (World, EntityId, EntityId) {
    let mut w = scene(Champion::Tristana);
    let a = w.actor(0);
    let b = at_pos(&mut w, 5, 400., 0.);
    targeted(&mut w, 0, Slot::E, b);
    for _ in 0..60 {
        go(&mut w, 1);
        if !w.s.effects.marks_on(b).is_empty() {
            break;
        }
    }
    let m = w.s.effects.marks_on(b)[0];
    assert_eq!(m.stacks, 0);
    assert!(matches!(m.kind, MarkKind::Attached { .. }));
    (w, a, b)
}

#[test]
fn zero_stack_bomb_roundtrips_and_detonates_once() {
    for full in [false, true] {
        let (mut w, a, b) = bomb();
        let until = w.s.effects.marks_on(b)[0].until;
        // Isolate the rejection from unrelated snapshot validation.
        let mut control = w.clone();
        control.s.effects.marks.get_mut(&b).unwrap()[0].stacks = 1;
        assert!(reload(&control).is_ok());
        let mut copy = reload(&w).unwrap();
        assert!(w.s.effects.valid(w.tick()), "zero at attachment is valid");
        for g in [&mut w, &mut copy] {
            let start = g.observe(0).unwrap().next_event;
            if full {
                for _ in 0..4 {
                    basic(g, a, b);
                }
            }
            let n = until + 3 - g.tick();
            go(g, n);
            let events = g.observe(0).unwrap().events;
            let hits: Vec<_> = events
                .iter()
                .filter(|e| {
                    e.id >= start
                        && e.kind == EventKind::Hit
                        && e.source == Some(a)
                        && e.target == Some(b)
                })
                .collect();
            assert_eq!(hits.len(), if full { 5 } else { 1 });
            assert_eq!(
                hits.last().unwrap().tick,
                if full { control.tick() } else { until }
            );
            assert!(g.s.effects.marks_on(b).is_empty());
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn zero_stacks_require_a_real_bomb_and_valid_references() {
    let (w, _, b) = bomb();
    for case in 0..10 {
        let mut invalid = w.clone();
        let m = &mut invalid.s.effects.marks.get_mut(&b).unwrap()[0];
        let MarkKind::Attached {
            key,
            cast,
            caster_life,
        } = &mut m.kind
        else {
            unreachable!()
        };
        match case {
            0 => m.kind = MarkKind::Bleed,
            1 => m.life += 1,
            2 => m.owner.generation += 1,
            3 => m.target.generation += 1,
            4 => key.rank = 0,
            5 => key.slot = Slot::Q,
            6 => *cast = 0,
            7 => *caster_life = 0,
            8 => m.stacks = u8::MAX,
            _ => m.pulses = Some(PulseSchedule::from_ms(0, 500, 500, 1000)),
        }
        assert!(
            matches!(reload(&invalid), Err(Reject::InvalidSnapshot)),
            "mutation {case}"
        );
    }
}

fn overdrive() -> (World, EntityId) {
    let mut w = scene(Champion::Blitzcrank);
    let a = w.actor(0);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, 60);
    assert!(w.s.scheduled.is_empty());
    (w, a)
}

#[test]
fn flurry_launch_offsets_are_absolute_and_never_advance_on_launch_tick() {
    let mut w = game();
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 450., 0.);
    w.s.heroes[0].focus = 4;
    aim(&mut w, 0, Slot::Q, 0., 0.);
    w.s.units[a].swing = Some(state::Windup {
        target: b,
        finish: 0,
        garen_q_rank: None,
    });
    go(&mut w, 1);
    let offsets: Vec<_> = w.s.scheduled.iter().map(|j| j.due).collect();
    assert_eq!(offsets, [3, 5, 7, 9]);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        let mut n = 0;
        for t in 1..=25 {
            go(g, 1);
            if offsets.contains(&t) {
                assert_eq!(
                    g.s.shots
                        .iter()
                        .filter(|p| p.owner == a && p.pos == Point::ZERO)
                        .count(),
                    1
                );
            }
            n += g
                .trace()
                .iter()
                .filter(|h| h.source == a && h.target == b)
                .count();
        }
        assert_eq!(n, 5);
        assert!(g.s.scheduled.is_empty());
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn end_selectors_accept_the_supported_routes_without_widening_area_end() {
    use definitions::{EndReason, Recipient};
    for (champ, slot) in [(Champion::Blitzcrank, Slot::W), (Champion::Jax, Slot::E)] {
        let w = scene(champ);
        let def = w.rules.spell(champ, slot).unwrap();
        // A terminal listener may be an action (QueryArea) or a status.
        let rule = def.matching(&[Trigger::OnEffectEnd]).next().unwrap();
        assert!(rule.valid_selector(), "{champ:?}");
        assert!(rule.valid_header(5));
        let mut broken = rule.clone();
        for reasons in [vec![], vec![EndReason::Expired, EndReason::Expired]] {
            broken.conditions = vec![Condition::EndReasonIn(reasons)];
            assert!(!broken.valid_selector());
        }
        let mut broken = rule.clone();
        broken.target = Recipient::EnemyHero;
        assert!(!broken.valid_selector());
        let mut broken = rule.clone();
        broken.from = None;
        assert!(!broken.valid_selector());
    }
    let w = game();
    let lux = w.rules.spell(Champion::Lux, Slot::E).unwrap();
    let mut area = lux.matching(&[Trigger::OnAreaEnd]).next().unwrap().clone();
    area.conditions = vec![Condition::EndReasonIn(vec![EndReason::Consumed])];
    assert!(!area.valid_selector());
}

#[test]
fn overdrive_rule_explicitly_filters_expiry_and_honors_event_budget() {
    let (mut w, a) = overdrive();
    let def = w.rules.spell(Champion::Blitzcrank, Slot::W).unwrap();
    let listener = def.effect(Trigger::OnEffectEnd);
    assert_eq!(listener.from.as_deref(), Some("attack_speed"));
    assert_eq!(
        listener.conditions,
        [Condition::EndReasonIn(vec![
            definitions::EndReason::Expired
        ])]
    );
    go(&mut w, 92);
    assert_eq!(w.tick(), 152);
    w.dispatch.budget.per_tick = 0;
    assert_eq!(w.step_ticks(1), Err(Reject::Capacity));
    assert_eq!(w.last_budget_failure().unwrap().tick, 152);
    assert_eq!(w.s.units[a].slow_until, 0);
}

#[test]
fn overdrive_instances_are_isolated_and_only_its_listener_fires() {
    let mut w = scene(Champion::Blitzcrank);
    let (a, b) = (w.actor(0), w.actor(1));
    w.s.cfg.roster[1] = Champion::Blitzcrank;
    w.s.heroes[1].champion = Champion::Blitzcrank;
    w.s.heroes[1].rank[1] = 1;
    w.refresh_stats(1);
    w.s.heroes[1].mana = w.s.heroes[1].max_mana;
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, 20);
    aim(&mut w, 1, Slot::W, 0., 0.);
    // Another application on the same target has no end listener.
    w.s.effects
        .apply(a, &mut w.s.units[a], b, 20, Status::AttackSpeed, 200, 0.4);
    go(&mut w, 132);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        for (t, source, other) in [(152, a, b), (172, b, a)] {
            let wait = t + 1 - g.tick();
            go(g, wait);
            let deliveries: Vec<_> = g
                .dispatch
                .delivered
                .iter()
                .filter(|m| m.trigger == Trigger::OnEffectEnd)
                .collect();
            assert_eq!(deliveries.len(), 1);
            assert_eq!(deliveries[0].source.owner, source);
            assert_eq!(deliveries[0].tick, t);
            assert_eq!(g.s.units[source].slow_until, t + ms(1500));
            assert_ne!(g.s.units[other].slow_until, t + ms(1500));
        }
        assert_eq!(g.s.units[a].bonus_attack_speed, 0.4);
        go(g, 29);
        assert_eq!(g.s.units[a].slow_until, 0);
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn overdrive_death_and_respawn_cancel_the_old_life() {
    let (mut w, a) = overdrive();
    let before = w.s.units[a].life;
    w.settle(vec![Impact::spell(w.actor(5), a, 20000., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.heroes[0].deaths, 1);
    w.s.heroes[0].respawn_tick = 61;
    w = reload(&w).unwrap();
    go(&mut w, 1);
    go(&mut w, 92);
    assert_eq!(w.s.units[a].life, before + 1);
    assert!(w.s.units[a].alive());
    assert_eq!(w.s.units[a].slow_until, 0);
    assert!(
        w.dispatch
            .delivered
            .iter()
            .all(|m| m.trigger != Trigger::OnEffectEnd)
    );
}

#[test]
fn the_expiring_effect_commits_before_a_new_order_on_the_same_tick() {
    let (mut w, a) = overdrive();
    // Isolate command arbitration without changing W's actual cooldown.
    w.s.heroes[0].ready[1] = 152;
    let cast = w.s.cast_id;
    w.submit(
        w.seat(0).unwrap(),
        Command {
            route: w.route(),
            seat: 0,
            seq: 1,
            tick: 152,
            kind: CommandKind::Cast {
                slot: Slot::W,
                point: Point::ZERO,
                target: None,
            },
        },
    )
    .unwrap();
    go(&mut w, 92);
    w = reload(&w).unwrap();
    go(&mut w, 1);
    let events: Vec<_> = w
        .dispatch
        .delivered
        .iter()
        .map(|m| (m.trigger, m.cast))
        .collect();
    assert_eq!(events.first(), Some(&(Trigger::OnEffectEnd, cast)));
    assert!(events.contains(&(Trigger::OnRelease, cast + 1)));
    assert_eq!(w.s.units[a].slow_until, 198);
    assert!(w.s.units[a].bonus_attack_speed > 0.);
    go(&mut w, 152);
    assert_eq!(w.s.units[a].slow_until, 350);
}

#[test]
fn replay_cutoff_with_four_pending_arrows_is_deterministic() {
    let route = Route::new(901, 1);
    let mut s = Recorded::new(route, Config::combat_fixture(184)).unwrap();
    let issue = |s: &mut Recorded, seq, kind| {
        let tick = s.world().tick();
        s.issue(
            s.world().seat(0).unwrap(),
            Command {
                route,
                seat: 0,
                tick,
                seq,
                kind,
            },
        )
        .unwrap();
    };
    issue(&mut s, 1, CommandKind::Learn(Slot::Q));
    issue(&mut s, 2, CommandKind::AttackMove(Point::new(2800., -440.)));
    for _ in 0..900 {
        s.step_ticks(1).unwrap();
        if s.world().s.heroes[0].focus == 4 {
            break;
        }
    }
    assert_eq!(s.world().s.heroes[0].focus, 4);
    issue(
        &mut s,
        3,
        CommandKind::Cast {
            slot: Slot::Q,
            point: Point::ZERO,
            target: None,
        },
    );
    for _ in 0..60 {
        s.step_ticks(1).unwrap();
        if !s.world().s.scheduled.is_empty() {
            break;
        }
    }
    let original = s.world();
    assert_eq!(original.s.scheduled.len(), 4);
    let mut tape = s.tape();
    let mut replayed = tape.play(Route::new(902, 1)).unwrap();
    let mut restored = reload(original).unwrap();
    for _ in 0..20 {
        assert_eq!(restored.hash(), replayed.hash());
        go(&mut restored, 1);
        go(&mut replayed, 1);
        assert_eq!(restored.trace(), replayed.trace());
    }
    let mut lost = original.clone();
    lost.s.scheduled.pop();
    tape.hash = lost.replay_digest().unwrap();
    assert!(matches!(tape.play(route), Err(Reject::InvalidSnapshot)));
}

#[test]
fn counter_strike_recast_and_expiry_share_one_terminal_event() {
    for early in [false, true] {
        let mut w = scene(Champion::Jax);
        let a = w.actor(0);
        let b = at_pos(&mut w, 5, 180., 0.);
        aim(&mut w, 0, Slot::E, 0., 0.);
        let due = ms(2000);
        go(&mut w, due - 1);
        let route = w.route();
        w.submit(
            w.seat(0).unwrap(),
            Command {
                route,
                seat: 0,
                seq: 1,
                tick: due - u32::from(early),
                kind: CommandKind::Cast {
                    slot: Slot::E,
                    point: Point::ZERO,
                    target: None,
                },
            },
        )
        .unwrap();
        let mut copy = reload(&w).unwrap();
        for g in [&mut w, &mut copy] {
            let mut delivered = 0;
            let mut damage = 0;
            for _ in 0..3 {
                go(g, 1);
                delivered += g
                    .dispatch
                    .delivered
                    .iter()
                    .filter(|m| {
                        m.trigger == Trigger::OnEffectEnd && m.destination == graph::System::Area
                    })
                    .count();
                damage += g
                    .trace()
                    .iter()
                    .filter(|e| e.target == b && e.source == a && e.loss > 0.)
                    .count();
            }
            assert_eq!((delivered, damage), (1, 1));
            assert!(g.s.heroes[0].runtime.defense.is_none());
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn overdrive_follows_attack_speed_lifetime_not_its_original_deadline() {
    let (mut w, a) = overdrive();
    let speed = w.s.units[a].bonus_attack_speed;
    assert!(speed > 0.);
    let id = w.s.effects.timed[&a]
        .iter()
        .find(|e| e.kind == Status::AttackSpeed)
        .unwrap()
        .id;
    w.s.effects
        .extend_self(a, &mut w.s.units[a], 212, &[Status::AttackSpeed], 60);
    assert!(
        w.s.effects.timed[&a]
            .iter()
            .any(|e| e.id == id && e.until == 212)
    );
    go(&mut w, 91);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        go(g, 2);
        assert_eq!(g.s.units[a].haste, 0.);
        assert_eq!(g.s.units[a].bonus_attack_speed, speed);
        assert_eq!(g.s.units[a].slow_until, 0);
        go(g, 59);
        assert_eq!(g.tick(), 212);
        assert_eq!(g.s.units[a].slow_until, 0);
        go(g, 1);
        assert_eq!(g.s.units[a].bonus_attack_speed, 0.);
        assert_eq!(g.s.units[a].slow_until, 258);
        assert_eq!(
            g.s.effects.timed[&a]
                .iter()
                .filter(|e| e.kind == Status::Slow)
                .count(),
            1
        );
        go(g, 46);
        assert_eq!(g.s.units[a].slow_until, 0);
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn dispel_overdrive_does_not_leave_a_delayed_slow() {
    let (mut w, a) = overdrive();
    let boosted = w.s.units[a].attack_speed;
    for _ in 0..2 {
        w.s.effects
            .clear(a, &mut w.s.units[a], Status::AttackSpeed, Some(a), 60);
    }
    assert_eq!(w.s.effects.ended.len(), 1);
    assert_eq!(
        w.s.effects.ended[0].reason,
        definitions::EndReason::Dispelled
    );
    assert_eq!(w.s.units[a].bonus_attack_speed, 0.);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        for _ in 60..200 {
            go(g, 1);
            assert!(g.s.units[a].attack_speed < boosted);
            assert_eq!(g.s.units[a].slow_until, 0, "tick {}", g.tick());
        }
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn end_follows_the_authored_producer_even_when_the_other_modifier_outlives_it() {
    // Rebind only the listener within the isolated graph. Both effects and
    // the slow are the supplied W definitions.
    let mut w = scene(Champion::Blitzcrank);
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Blitzcrank, Slot::W);
    def.effects
        .iter_mut()
        .find(|e| e.key == "self_slow")
        .unwrap()
        .from = Some("movement_speed".into());
    def.index = Some(Box::new(graph::EventIndex::build(def)));
    let a = w.actor(0);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, 60);
    w.s.effects
        .extend_self(a, &mut w.s.units[a], 212, &[Status::AttackSpeed], 60);
    assert_eq!(
        w.s.effects.timed[&a]
            .iter()
            .filter(|e| e.on_end.is_some())
            .count(),
        1
    );
    w = reload(&w).unwrap();
    go(&mut w, 93);
    assert_eq!(w.s.units[a].slow_until, 198);
    assert!(w.s.units[a].bonus_attack_speed > 0.);
    go(&mut w, 60);
    assert_eq!(w.s.units[a].slow_until, 0);
}

#[test]
fn replacing_or_refreshing_an_instance_never_reuses_the_retired_cast() {
    for replace in [false, true] {
        let (mut w, a) = overdrive();
        let first = w.s.effects.timed[&a]
            .iter()
            .find(|e| e.on_end.is_some())
            .unwrap();
        let first_id = first.id;
        let inv = **first.on_end.as_ref().unwrap();
        if replace {
            let def = std::sync::Arc::get_mut(&mut w.rules)
                .unwrap()
                .test_spell_mut(Champion::Blitzcrank, Slot::W);
            def.effects[inv.producer.unwrap() as usize]
                .stacking
                .as_mut()
                .unwrap()
                .on_reapply = definitions::Reapply::NewInstance;
        }
        // An internal reapplication, without adding a recast to the spell.
        w.s.cast_id += 1;
        let cast = w.s.cast_id;
        let updated = spellbook::Invocation {
            cast,
            producer: None,
            ..inv
        };
        w.dispatch_entry(updated, Trigger::OnRelease, &mut vec![]);
        let next = w.s.effects.timed[&a]
            .iter()
            .find(|e| e.on_end.is_some())
            .unwrap();
        assert_eq!(next.on_end.as_ref().unwrap().cast, cast);
        assert_eq!(next.id != first_id, replace);
        assert_eq!(w.s.effects.ended.len(), usize::from(replace));
        if replace {
            let end = &w.s.effects.ended[0];
            assert_eq!(
                (end.id, end.inv.cast, end.reason),
                (first_id, inv.cast, definitions::EndReason::Replaced)
            );
        }
        let mut copy = reload(&w).unwrap();
        for g in [&mut w, &mut copy] {
            go(g, 93);
            assert_eq!(g.s.units[a].slow_until, 0);
            go(g, 60);
            assert_eq!(g.s.units[a].slow_until, 258);
            assert_eq!(
                g.dispatch
                    .delivered
                    .iter()
                    .filter(|m| m.trigger == Trigger::OnEffectEnd && m.cast == cast)
                    .count(),
                1
            );
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn independent_end_bindings_and_ambiguous_shared_reapplication() {
    use definitions::{Reapply, Scope};
    let mut w = scene(Champion::Blitzcrank);
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Blitzcrank, Slot::W);
    let speed = def
        .effects
        .iter()
        .position(|e| e.key == "attack_speed")
        .unwrap();
    def.effects[speed].stacking.as_mut().unwrap().on_reapply = Reapply::AddStack;
    assert!(graph::EventIndex::compile_spell(def).is_err());
    let p = def.effects[speed].stacking.as_mut().unwrap();
    p.scope = Scope::Independent;
    p.on_reapply = Reapply::NewInstance;
    def.index = Some(Box::new(graph::EventIndex::build(def)));
    let a = w.actor(0);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, 60);
    let inv = **w.s.effects.timed[&a]
        .iter()
        .find_map(|e| e.on_end.as_ref())
        .unwrap();
    w.s.cast_id += 1;
    w.dispatch_entry(
        spellbook::Invocation {
            cast: w.s.cast_id,
            producer: None,
            ..inv
        },
        Trigger::OnRelease,
        &mut vec![],
    );
    assert_eq!(
        w.s.effects.timed[&a]
            .iter()
            .filter(|e| e.on_end.is_some())
            .count(),
        2
    );
    w = reload(&w).unwrap();
    let mut casts = vec![];
    for _ in 60..214 {
        go(&mut w, 1);
        casts.extend(
            w.dispatch
                .delivered
                .iter()
                .filter(|m| m.trigger == Trigger::OnEffectEnd)
                .map(|m| (m.tick, m.cast)),
        );
    }
    assert_eq!(casts, [(152, inv.cast), (212, inv.cast + 1)]);
}

#[test]
fn corrupted_listener_identity_is_not_a_valid_checkpoint() {
    let (w, a) = overdrive();
    for case in 0..6 {
        let mut g = w.clone();
        let row =
            g.s.effects
                .timed
                .get_mut(&a)
                .unwrap()
                .iter_mut()
                .find(|e| e.on_end.is_some())
                .unwrap();
        let inv = row.on_end.as_mut().unwrap();
        match case {
            0 => inv.owner.generation += 1,
            1 => inv.owner_life += 1,
            2 => inv.cast = 0,
            3 => inv.producer = Some(250),
            4 => inv.producer = None,
            _ => row.kind = Status::Shield,
        }
        assert!(
            matches!(reload(&g), Err(Reject::InvalidSnapshot)),
            "mutation {case}"
        );
    }
}

#[test]
fn shield_spend_and_area_rescan_preserve_unrelated_effects() {
    let mut w = game();
    let (a, b) = (w.actor(0), w.actor(1));
    for (source, amount, until) in [(a, 80., 60), (b, 90., 100)] {
        w.s.effects.apply(
            a,
            &mut w.s.units[a],
            source,
            0,
            Status::Shield,
            until,
            amount,
        );
    }
    w.s.effects
        .spend(a, &mut w.s.units[a], Status::Shield, 150., 0);
    let first = &w.s.effects.timed[&a][0];
    assert_eq!(first.amount, 60.);
    assert_eq!(w.s.effects.timed[&a].len(), 2);
    w.s.effects
        .spend(a, &mut w.s.units[a], Status::Shield, 90., 0);
    assert_eq!(w.s.effects.timed[&a].len(), 1);
    assert_eq!(w.s.effects.timed[&a][0].source, b);
    w.s.effects
        .apply(a, &mut w.s.units[a], b, 0, Status::Silence, 20, 0.);
    w.s.effects
        .apply(a, &mut w.s.units[a], b, 0, Status::AreaSilence, 40, 0.);
    w.s.effects.begin_area_scan(&mut w.s.units, 0);
    assert_eq!(w.s.units[a].silence, 20);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        go(g, 101);
        assert_eq!(g.s.units[a].shield, 0.);
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn bleed_refresh_and_torment_keep_distinct_same_tick_claims_and_schools() {
    use crate::{combat::AttackTag, hit_history::Window, periodic::Effect};
    let mut w = game();
    let a = at_pos(&mut w, 6, 0., 0.);
    let b = at_pos(&mut w, 0, 200., 0.);
    w.s.heroes[6].items[0] = 3071;
    basic(&mut w, a, b);
    go(&mut w, 12);
    basic(&mut w, a, b);
    let bleed =
        *w.s.effects
            .marks_on(b)
            .iter()
            .find(|m| m.kind == MarkKind::Bleed)
            .unwrap();
    assert_eq!(bleed.stacks, 2);
    assert_eq!(bleed.pulses.unwrap().next(), 38);
    go(&mut w, 10);
    w.pulse_ms(a, b, Effect::Torment(School::Magic), 10., [500, 500, 3000]);
    let burn = w.s.effects.periodic[0].id;
    go(&mut w, 15);
    let mut copy = reload(&w).unwrap();
    for g in [&mut w, &mut copy] {
        go(g, 1);
        assert!(g.trace().is_empty());
        let mut hits = Vec::new();
        g.pulses(&mut hits, crate::periodic::PulsePass::BeforeHits);
        g.blood_ticks(&mut hits);
        assert_eq!(hits.len(), 2);
        for (h, (id, school, base)) in hits.iter().zip([
            (burn, DamageType::Magic, 10.),
            (bleed.id, DamageType::Physical, bleed.amount),
        ]) {
            assert_eq!(
                (h.owner, h.target, h.damage_type, h.damage, h.tag),
                (a, b, school, base, AttackTag::Periodic)
            );
            assert_eq!(h.window, Some(Window::Pulse { id, due: 38 }));
        }
        let carve = g.s.units[b].carve_reduction;
        hits.extend_from_within(..);
        g.settle(hits).unwrap();
        assert_eq!(g.trace().len(), 2);
        assert!(g.trace()[0].event_id < g.trace()[1].event_id);
        assert!(g.s.units[b].carve_reduction > carve);
        let current =
            g.s.effects
                .marks_on(b)
                .iter()
                .find(|m| m.kind == MarkKind::Bleed)
                .unwrap();
        assert_eq!((current.stacks, current.until), (2, bleed.until));
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn final_dot_pulse_can_be_refreshed_without_a_second_hit() {
    use crate::periodic::{Effect, PulsePass};
    let mut w = game();
    let (a, b) = (w.actor(1), w.actor(5));
    let kind = Effect::Torment(School::Magic);
    w.pulse_ms(a, b, kind, 12., [500, 500, 3000]);
    go(&mut w, 91);
    let mut hits = vec![];
    let id = w.s.effects.periodic[0].id;
    w.pulses(&mut hits, PulsePass::BeforeHits);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].damage, 12.);
    w.pulse_ms(a, b, kind, 14., [500, 500, 3000]);
    w.pulses(&mut hits, PulsePass::AfterHits);
    assert_eq!(hits.len(), 1);
    assert_eq!(w.s.effects.periodic[0].id, id);
    assert_eq!(w.s.effects.periodic[0].schedule.next(), 107);
}
