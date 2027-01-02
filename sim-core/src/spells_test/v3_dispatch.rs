//! Exercise the compiled path with real casts, snapshots and queue boundaries.
use super::*;
use crate::{
    dispatch::{Budget, Queue, Stage},
    duels::install_test_catalog,
    graph::System,
};
use serde_json::json;

fn catalog_spell<'a>(c: &'a mut Catalog, champ: &str, slot: usize) -> &'a mut Ability {
    &mut c.kits.iter_mut().find(|k| k.key == champ).unwrap().spells[slot]
}

#[test]
fn two_release_producers_isolate_damage_and_control_at_runtime() {
    for reverse in [false, true] {
        let mut c = read_catalog(PACK).unwrap();
        let q = catalog_spell(&mut c, "lux", 1);
        let mut def = serde_json::to_value(&*q).unwrap();
        // Duplicate the actual linear action with another copy of the same
        // binding. Only the original action's root is allowed to fire.
        let effects = def["effects"].as_array_mut().unwrap();
        let mut action = effects
            .iter()
            .find(|r| r["key"] == "launch")
            .unwrap()
            .clone();
        let mut hit = effects
            .iter()
            .find(|r| r["key"] == "damage")
            .unwrap()
            .clone();
        action["key"] = json!("second");
        hit["key"] = json!("second_hit");
        hit["from"] = json!("second");
        hit["basic_effects"][0]["Damage"]["amount"] = json!({"by_rank":[40,60,80,100,120]});
        effects.extend([action, hit]);
        if reverse {
            effects.reverse()
        }
        *q = serde_json::from_value(def).unwrap();
        assert!(q.valid("lux", 1));
        let mut w = game();
        install_test_catalog(&mut w, c);
        at_pos(&mut w, 8, 0., 0.);
        let victim = at_pos(&mut w, 0, 400., 0.);
        aim(&mut w, 8, Slot::Q, 900., 0.);
        go(&mut w, 10);
        assert_eq!(w.s.magic.flights.len(), 2);
        let mut hits = Vec::new();
        for _ in 0..20 {
            go(&mut w, 1);
            hits.extend(
                w.trace()
                    .iter()
                    .filter(|h| h.target == victim)
                    .map(|h| h.loss as u32),
            )
        }
        hits.sort();
        assert_eq!(hits, [40, 80]);
        assert!(w.s.units[victim].root > w.tick());
    }
}

#[test]
fn same_tick_sources_are_not_deduped_by_storage_positions() {
    let mut w = game();
    let a = at_pos(&mut w, 8, 0., 0.);
    let v = at_pos(&mut w, 0, 300., 0.);
    aim(&mut w, 8, Slot::E, 300., 0.);
    go(&mut w, 30);
    let owner = w.s.magic.areas[0].spell.owner;
    assert_eq!(owner, a);
    let mut op = *w
        .dispatch
        .delivered
        .iter()
        .find(|m| m.destination == System::Effect)
        .unwrap();
    op.tick = w.tick();
    let mut q = Queue::default();
    let mut state = None;
    for _ in 0..3 {
        q.begin();
        for n in 0..50 {
            let mut m = op;
            m.event += n;
            m.source.path.event = m.event;
            m.source.path.root = m.event;
            assert!(m.valid_target(&w));
            q.post(m);
            q.post(m);
        }
        let batch = q.take(Stage::Effects);
        assert_eq!(batch.len(), 50);
        assert!(
            batch
                .iter()
                .all(|m| m.cast == op.cast && m.source.owner == owner)
        );
        let capacity = q.scratch_capacity();
        assert_eq!(*state.get_or_insert(capacity), capacity);
    }
    assert_eq!(v, w.actor(0));
}

#[test]
fn index_and_dispatch_cost_single_world() {
    let mut w = World::new(
        Route::new(1, 1),
        Config {
            map: MapKind::Teamfight,
            ..Config::combat_rift(71)
        },
    )
    .unwrap();
    let indexes = w
        .rules
        .kits
        .iter()
        .flat_map(|kit| &kit.spells)
        .map(|s| s.index.as_ref().unwrap().bytes())
        .sum::<usize>();
    let start = std::time::Instant::now();
    let mut work = 0;
    let mut peak = 0;
    let mut peak_jobs = 0;
    let mut emitted = 0;
    for _ in 0..1800 {
        go(&mut w, 1);
        let n = w.dispatch.tick_work();
        work += n;
        peak = peak.max(n);
        emitted += w.dispatch.delivered.len();
        peak_jobs = peak_jobs.max(w.dispatch.delivered.len());
    }
    assert!(emitted > 0 && work > emitted);
    assert!(peak < w.dispatch.budget.per_tick);
    println!(
        "single-world sample: 1800 ticks in {:?}, {indexes} bytes in static listener indexes, {work} work units, {emitted} messages, peak {peak} work / {peak_jobs} messages per tick, scratch capacities {:?}",
        start.elapsed(),
        w.dispatch.scratch_capacity()
    );
}

#[test]
fn guard_and_clock_state_detection_covers_corrupt_snapshots() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    aim(&mut w, 8, Slot::E, 420., 0.);
    go(&mut w, 10);
    let flight = w.s.magic.flights.iter().next().unwrap().0;
    w.s.magic.flights[flight].homing = Some((w.actor(3), 1));
    assert!(matches!(
        World::restore(w.route(), &w.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
}

#[test]
fn telemetry_reports_cause_without_overwriting_on_failure() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    aim(&mut w, 8, Slot::E, 410., 0.);
    w.dispatch.budget.per_root = 1;
    assert_eq!(w.step_ticks(15), Err(Reject::Capacity));
    let detail = w.last_budget_failure().unwrap();
    assert_eq!(detail.tick, w.tick());
    assert_eq!(detail.root_work, 1);
    assert!(detail.root > 0);
    assert_eq!(detail.depth, 0);
    assert_eq!(detail.tick_work, 1);
    assert_eq!(detail.rule, Some(0));
    assert_eq!(detail.cast, Some(1));
}

#[test]
fn q1_q2_arrival_dispatches_once_after_flight_before_area_scan() {
    let mut w = game();
    let owner = at_pos(&mut w, 8, 0., 0.);
    let victim = at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 8, Slot::E, 400., 0.);
    let finish = w.s.heroes[8].cast.unwrap().finish;
    go(&mut w, finish + 1);
    assert_eq!(
        w.s.shots.iter().find(|p| p.owner == owner).unwrap().pos,
        w.s.units[owner].pos
    );
    while w.s.magic.areas.is_empty() && w.tick() < 40 {
        go(&mut w, 1)
    }
    let tick = w.tick() - 1;
    let field = &w.s.magic.areas[0];
    assert_eq!(field.start, tick);
    let delivered = &w.dispatch.delivered;
    let n = |system| delivered.iter().filter(|m| m.destination == system).count();
    assert_eq!(n(System::Area), 1);
    assert_eq!(n(System::Vision), 1);
    assert_eq!(n(System::Effect), 1);
    assert_eq!(n(System::Damage), 0);
    assert!(
        delivered
            .iter()
            .all(|m| m.tick == tick && m.cast == field.spell.cast)
    );
    assert!(w.s.units[victim].moving_speed(w.tick()) < w.s.units[victim].ms);
    aim(&mut w, 8, Slot::E, 400., 0.);
    go(&mut w, 1);
    assert_eq!(
        w.dispatch
            .delivered
            .iter()
            .filter(|m| m.destination == System::Damage)
            .count(),
        1
    );
    assert_eq!(w.trace().iter().filter(|h| h.target == victim).count(), 1);
}

#[test]
fn q3_q5_message_identity_sort_and_stale_target() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    let v = at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 8, Slot::E, 400., 0.);
    go(&mut w, 28);
    let mut first = *w
        .dispatch
        .delivered
        .iter()
        .find(|m| m.destination == System::Effect)
        .unwrap();
    // The recorded operation already finished last tick.
    assert!(!first.valid_target(&w));
    first.tick = w.tick();
    assert!(first.valid_target(&w));
    let mut other = first;
    other.event += 1;
    other.source.path.event = other.event;
    let mut expected = None;
    for pair in [[first, other], [other, first]] {
        let mut queue = Queue::default();
        for job in pair {
            queue.post(job)
        }
        queue.post(pair[0]);
        let batch = queue.take(Stage::Effects);
        assert_eq!(batch.len(), 2);
        let order = batch.iter().map(|m| m.event).collect::<Vec<_>>();
        assert_eq!(*expected.get_or_insert(order.clone()), order);
        queue.post(first);
        assert!(queue.take(Stage::Effects).is_empty());
    }
    w.s.units[v].life += 1;
    assert!(!first.valid_target(&w));
}

#[test]
fn q4_local_and_cross_system_work_share_limits() {
    for (max_depth, per_root, per_tick) in [(1, 8, 8), (8, 2, 8), (8, 8, 2)] {
        let mut q = Queue::default();
        q.budget = Budget {
            max_depth,
            per_root,
            per_tick,
        };
        assert!(q.charge(1, 0).is_ok());
        assert!(q.charge(1, 1).is_ok());
        assert_eq!(q.charge(1, 2), Err(Reject::Capacity));
    }
    let mut q = Queue::default();
    q.budget = Budget {
        max_depth: 10,
        per_root: 2,
        per_tick: 3,
    };
    q.charge(1, 0).unwrap();
    q.charge(1, 1).unwrap();
    q.charge(2, 0).unwrap();
    assert_eq!(q.charge(3, 0), Err(Reject::Capacity));
}

#[test]
fn recast_entry_count_and_owner_isolation() {
    let mut w = game();
    let id = at_pos(&mut w, 3, 0., 0.);
    let mana = w.s.heroes[3].mana;
    for k in 0..3 {
        let x = w.s.units[id].pos.x;
        aim(&mut w, 3, Slot::R, x + 150., 0.);
        assert_eq!(
            w.dispatch
                .entries
                .iter()
                .filter(|t| **t == Trigger::OnRelease)
                .count(),
            usize::from(k == 0)
        );
        assert_eq!(
            w.dispatch
                .entries
                .iter()
                .filter(|t| **t == Trigger::OnRecast)
                .count(),
            usize::from(k > 0)
        );
        assert_eq!(w.s.heroes[3].runtime.recasts, 2 - k);
        assert_eq!(
            point(&mut w, 3, Slot::R, x + 200., 0.),
            Err(Reject::Cooldown)
        );
        assert_eq!(w.dispatch.entries.len(), 1);
        go(&mut w, ms(1000));
    }
    assert!(w.s.heroes[3].mana >= mana - 100.);
    assert_eq!(w.s.heroes[3].runtime.recasts, 0);
}

#[test]
fn end_reason_and_target_ref_are_live_authoring_data() {
    for manual in [false, true] {
        let mut c = read_catalog(PACK).unwrap();
        let e = catalog_spell(&mut c, "lux", 3);
        e.effects
            .iter_mut()
            .find(|r| r.key == "damage")
            .unwrap()
            .conditions = vec![Condition::EndReasonIn(vec![definitions::EndReason::Recast])];
        let mut w = game();
        install_test_catalog(&mut w, c);
        at_pos(&mut w, 8, 0., 0.);
        let v = at_pos(&mut w, 0, 400., 0.);
        aim(&mut w, 8, Slot::E, 400., 0.);
        go(&mut w, 28);
        if manual {
            aim(&mut w, 8, Slot::E, 400., 0.)
        } else {
            let wait = w.s.magic.areas[0].until - w.tick();
            go(&mut w, wait)
        }
        go(&mut w, 1);
        assert!(w.s.magic.areas.is_empty());
        assert_eq!(w.trace().iter().any(|e| e.target == v), manual);
    }
}

#[test]
fn authored_homing_quota_and_repeat_multiplier_control_distribution() {
    let mut c = read_catalog(PACK).unwrap();
    let p = catalog_spell(&mut c, "ahri", 2).projectile_mut().unwrap();
    p.max_per_target = Some(2);
    p.repeat_multiplier = Some(0.5);
    let mut w = game();
    install_test_catalog(&mut w, c);
    at_pos(&mut w, 3, 0., 0.);
    let a = at_pos(&mut w, 5, 250., 0.);
    let b = at_pos(&mut w, 6, 450., 0.);
    aim(&mut w, 3, Slot::W, 0., 0.);
    go(&mut w, ms(250) + 1);
    let mut launches =
        w.s.shots
            .iter()
            .filter_map(|s| {
                if let state::Payload::Spell(key) = s.kind {
                    Some((w.s.magic.flights[key].homing.unwrap().0, s.damage as u32))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
    launches.sort();
    let mut expected = vec![(a, 40), (a, 20), (b, 40)];
    expected.sort();
    assert_eq!(launches, expected);
}

#[test]
fn invalid_producer_or_causal_path_cannot_survive_snapshot() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    aim(&mut w, 8, Slot::E, 650., 0.);
    go(&mut w, 11);
    let id = w.s.magic.flights.iter().next().unwrap().0;
    for fault in 0..4 {
        let mut copy = w.clone();
        let spell = &mut copy.s.magic.flights[id].spell;
        match fault {
            0 => spell.producer = Some(250),
            1 => spell.producer = None,
            2 => spell.producer = Some(1),
            _ => spell.path.event = u64::MAX,
        }
        assert!(matches!(
            World::restore(copy.route(), &copy.snapshot().unwrap()),
            Err(Reject::InvalidSnapshot)
        ));
    }
}

#[test]
fn area_damage_and_reflection_share_the_launch_root_and_one_serial() {
    let mut w = game();
    at_pos(&mut w, 8, 0., 0.);
    let v = at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 8, Slot::E, 400., 0.);
    go(&mut w, 28);
    w.s.units[v].reflect = 0.5;
    let mut resumed = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for active in [&mut w, &mut resumed] {
        let root = active.s.magic.areas[0].spell.path.root;
        aim(active, 8, Slot::E, 400., 0.);
        go(active, 1);
        let request = active
            .dispatch
            .delivered
            .iter()
            .find(|m| m.destination == System::Damage)
            .unwrap();
        let [hit, bounce] = active.trace() else {
            panic!("missing area or reflected hit")
        };
        assert!(hit.context.unwrap().area);
        assert_eq!(hit.root_event_id, root);
        assert_eq!(hit.parent_event_id, Some(request.event));
        assert!(request.event < hit.event_id);
        assert_eq!(bounce.parent_event_id, Some(hit.event_id));
        assert_eq!(bounce.root_event_id, root);
        assert_eq!(bounce.depth, hit.depth + 1);
    }
    assert_eq!(w.hash(), resumed.hash());
    assert_eq!(w.trace(), resumed.trace());
}

#[test]
fn exhausted_world_budget_rejects_before_hp_commit() {
    let mut w = game();
    let (a, b) = (w.actor(0), w.actor(5));
    let hp = w.s.units[b].hp;
    w.dispatch.budget.per_tick = 1;
    w.s.magic
        .immediate
        .extend([Impact::basic(a, b, 100.), Impact::basic(a, b, 100.)]);
    assert_eq!(w.step_ticks(1), Err(Reject::Capacity));
    assert_eq!(w.tick(), 0);
    assert_eq!(w.s.units[b].hp, hp);
    assert!(w.trace().is_empty());
    assert!(
        w.snapshot().is_err(),
        "cannot persist a partial failed tick"
    );
    assert_eq!(w.step_ticks(1), Err(Reject::Capacity));
}

#[test]
fn repeated_ability_reward_respects_configured_grant_and_cap() {
    let mut c = read_catalog(PACK).unwrap();
    let a = catalog_spell(&mut c, "ahri", 4);
    let mut grant = false;
    for op in a
        .effects
        .iter_mut()
        .flat_map(|r| r.basic_effects.iter_mut())
    {
        if let BasicEffect::GrantRecast { amount } = op {
            *amount = 2;
            grant = true
        }
    }
    assert!(grant);
    let mut w = game();
    install_test_catalog(&mut w, c);
    at_pos(&mut w, 3, 0., 0.);
    aim(&mut w, 3, Slot::R, 200., 0.);
    w.s.heroes[3].runtime.recasts = 0;
    w.essence(3, true);
    assert_eq!(w.s.heroes[3].runtime.recasts, 2);
    w.essence(3, true);
    assert_eq!(w.s.heroes[3].runtime.recasts, 3);
}

#[test]
fn independent_arrivals_keep_the_same_hash_after_reversing_projectile_rows() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[9] = Champion::Lux;
    let mut w = game_with_config(cfg);
    for (i, y) in [(8, 0.), (9, 250.)] {
        at_pos(&mut w, i, 0., y);
        aim(&mut w, i, Slot::E, 600., y);
    }
    go(&mut w, 14);
    let mut b = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let mut rows = b.s.shots.iter().collect::<Vec<_>>();
    b.s.shots = Default::default();
    while let Some(p) = rows.pop() {
        b.s.shots.push(p)
    }
    go(&mut w, 20);
    go(&mut b, 20);
    assert_eq!(w.s.magic.areas.len(), 2);
    assert_eq!(w.hash(), b.hash());
}

#[test]
fn corrupted_delayed_action_cannot_become_an_unrelated_rule() {
    let mut w = game();
    let v = at_pos(&mut w, 3, 0., 0.);
    aim(&mut w, 3, Slot::W, 0., 0.);
    go(&mut w, 2);
    for case in 0..4 {
        let mut corrupt = w.clone();
        let inv = &mut corrupt.s.heroes[3].runtime.pending.as_mut().unwrap().0;
        match case {
            0 => inv.owner = corrupt.s.heroes[5].id,
            1 => inv.producer = Some(127),
            2 => inv.max_mana = f64::NAN,
            _ => inv.path.event = u64::MAX,
        }
        assert!(
            matches!(
                World::restore(corrupt.route(), &corrupt.snapshot().unwrap()),
                Err(Reject::InvalidSnapshot)
            ),
            "{v:?} {case}"
        );
    }
}
