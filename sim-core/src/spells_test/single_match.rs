//! One world at a time. Use the real admission queue, not direct World::cast.
use super::*;

fn submit(
    w: &mut World,
    seat: u8,
    seq: u64,
    tick: u32,
    kind: CommandKind,
) -> Result<Receipt, Reject> {
    w.submit(
        w.seat(seat)?,
        Command {
            route: w.route(),
            seat,
            seq,
            tick,
            kind,
        },
    )
}
fn cast_at(slot: Slot, target: EntityId) -> CommandKind {
    CommandKind::Cast {
        slot,
        point: Point::new(200., 0.),
        target: Some(target),
    }
}
fn outcome(w: &World, seat: u8, seq: u64) -> EventKind {
    let source = w.actor(seat);
    let f = w.observe(seat).unwrap();
    let events: Vec<_> = f
        .events
        .iter()
        .filter(|e| e.source == Some(source) && e.seq == Some(seq))
        .collect();
    assert_eq!(events.len(), 1);
    events[0].kind
}

fn nearby_unit(w: &mut World, kind: Kind, team: Team) -> EntityId {
    let mut unit = state::Unit::blank(kind, team, Point::new(200., 0.), 100);
    unit.hp = 500.;
    unit.max_hp = 500.;
    let id = w.s.units.insert(unit);
    w.rebuild_index();
    id
}

#[test]
fn targeted_casts_check_team_and_unit_kind_before_charging() {
    use Kind::*;
    for (seat, slot) in [
        (1, Slot::R),
        (2, Slot::Q),
        (6, Slot::R),
        (7, Slot::R),
        (9, Slot::E),
    ] {
        let own = Team::of(seat);
        for team in [own, own.opp(), Team::Neutral] {
            for &kind in Kind::ALL {
                if (kind == Monster) != (team == Team::Neutral) {
                    continue;
                }
                let mut w = game();
                at_pos(&mut w, seat, 0., 0.);
                let target = if kind == Hero {
                    at_pos(&mut w, if team == Team::Blue { 0 } else { 5 }, 200., 0.)
                } else {
                    nearby_unit(&mut w, kind, team)
                };
                let before = w.observe(seat).unwrap().me;
                submit(&mut w, seat, 1, 0, cast_at(slot, target)).unwrap();
                go(&mut w, 1);
                let allowed = match seat {
                    9 => team == own && kind == Hero,
                    2 => team != own && (kind.minion() || matches!(kind, Hero | Monster | Summon)),
                    _ => team != own && kind == Hero,
                };
                let expected = if allowed {
                    EventKind::Applied
                } else {
                    EventKind::Rejected(Reject::InvalidTarget)
                };
                assert_eq!(outcome(&w, seat, 1), expected, "{seat} {team:?} {kind:?}");
                if !allowed {
                    let after = w.observe(seat).unwrap().me;
                    assert_eq!((after.mana, after.ready), (before.mana, before.ready));
                }
            }
        }
    }
}

#[test]
fn target_categories_come_from_the_catalog() {
    let mut catalog = read_catalog(PACK).unwrap();
    let kit = catalog
        .kits
        .iter()
        .position(|k| k.key == "morgana")
        .unwrap();
    catalog.kits[kit].spells[3]
        .target_filter
        .as_mut()
        .unwrap()
        .kinds = TargetKinds::default();
    assert!(!catalog.valid());
    catalog.kits[kit].spells[3]
        .target_filter
        .as_mut()
        .unwrap()
        .kinds = [Kind::Melee].into_iter().collect();
    catalog.kits[kit].spells[1].target_filter = catalog.kits[kit].spells[3].target_filter;
    assert!(!catalog.valid());
    catalog.kits[kit].spells[1].target_filter = None;
    let mut w = game();
    crate::duels::install_test_catalog(&mut w, catalog);
    let caster = at_pos(&mut w, 9, 0., 0.);
    let minion = nearby_unit(&mut w, Kind::Melee, Team::Red);
    submit(&mut w, 9, 1, 0, cast_at(Slot::E, caster)).unwrap();
    submit(&mut w, 9, 2, 0, cast_at(Slot::E, minion)).unwrap();
    go(&mut w, 1);
    assert_eq!(
        outcome(&w, 9, 1),
        EventKind::Rejected(Reject::InvalidTarget)
    );
    assert_eq!(outcome(&w, 9, 2), EventKind::Applied);
    assert!(w.s.units[minion].magic_shield > 0.);
    assert_eq!(w.s.units[caster].magic_shield, 0.);
}

#[test]
fn hidden_or_untargetable_is_rechecked_at_execution() {
    for delay in [1, 7, 8, 15, 60] {
        for hidden in [false, true] {
            let mut w = game();
            at_pos(&mut w, 2, 0., 0.);
            let target = at_pos(&mut w, 5, 200., 0.);
            let inputs = [
                CommandKind::Attack(target),
                cast_at(Slot::Q, target),
                CommandKind::Smite(target),
            ];
            for (i, &cmd) in inputs.iter().enumerate() {
                submit(&mut w, 2, i as u64 + 1, delay, cmd).unwrap();
            }
            go(&mut w, delay);
            if hidden {
                at_pos(&mut w, 5, -6000., 0.);
            } else {
                w.s.units[target].untargetable = delay + 1;
            }
            let before = w.hash();
            for &cmd in &inputs {
                assert_eq!(
                    submit(&mut w, 2, 4, delay, cmd).unwrap_err(),
                    Reject::InvalidTarget
                );
                assert_eq!(before, w.hash());
            }
            let me = w.observe(2).unwrap().me;
            go(&mut w, 1);
            for seq in 1..=3 {
                assert_eq!(
                    outcome(&w, 2, seq),
                    EventKind::Rejected(Reject::InvalidTarget)
                )
            }
            let after = w.observe(2).unwrap().me;
            assert_eq!(
                (me.mana, me.ready, me.smites, me.order),
                (after.mana, after.ready, after.smites, after.order)
            );
            if !hidden {
                submit(&mut w, 2, 4, delay + 1, CommandKind::Attack(target)).unwrap();
            }
        }
    }
}

#[test]
fn brush_hides_one_way_but_does_not_stop_a_directional_arrow() {
    let nav = rift();
    let (a, b) = (0..295 * 296)
        .find_map(|i| {
            let a = nav.center(i);
            let b = a + Point::new(350., 0.);
            (a.len() < 3300.
                && nav.brush(a)
                && !nav.brush(b)
                && nav.sight(a, b)
                && !nav.sight(b, a)
                && nav.walkable(a, 35., Team::Red)
                && nav.walkable(b, 35., Team::Blue))
            .then_some((a, b))
        })
        .unwrap();
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(42)).unwrap();
    let foe = at_pos(&mut w, 5, a.x, a.y);
    let hero = at_pos(&mut w, 0, b.x, b.y);
    w.record_sight();
    assert!(w.visible(Team::Red, &w.s.units[hero]));
    assert!(!w.visible(Team::Blue, &w.s.units[foe]));
    assert_eq!(
        submit(&mut w, 0, 1, 0, CommandKind::Attack(foe)).unwrap_err(),
        Reject::InvalidTarget
    );
    submit(&mut w, 5, 1, 0, CommandKind::Attack(hero)).unwrap();
    submit(&mut w, 5, 2, 0, CommandKind::Stop).unwrap();
    submit(&mut w, 0, 1, 0, CommandKind::Learn(Slot::W)).unwrap();
    submit(
        &mut w,
        0,
        2,
        0,
        CommandKind::Cast {
            slot: Slot::W,
            point: a,
            target: None,
        },
    )
    .unwrap();
    let mut hits = 0;
    for _ in 0..50 {
        go(&mut w, 1);
        hits += w
            .trace()
            .iter()
            .filter(|h| h.source == hero && h.target == foe && h.loss > 0.)
            .count();
    }
    assert_eq!(outcome(&w, 5, 1), EventKind::Applied);
    assert_eq!(outcome(&w, 0, 2), EventKind::Applied);
    assert_eq!(hits, 1);
}

#[test]
fn same_tick_learn_cast_and_windup_boundary() {
    for reverse in [true, false] {
        let mut w = World::new(Route::new(1, 1), Config::combat_rift(903)).unwrap();
        let mut acts = [
            CommandKind::Learn(Slot::W),
            CommandKind::Cast {
                slot: Slot::W,
                point: Point::ZERO,
                target: None,
            },
        ];
        if reverse {
            acts.reverse()
        }
        for (i, cmd) in acts.into_iter().enumerate() {
            submit(&mut w, 0, i as u64 + 1, 0, cmd).unwrap();
        }
        let mana = w.s.heroes[0].mana;
        go(&mut w, 1);
        if reverse {
            assert_eq!(outcome(&w, 0, 1), EventKind::Rejected(Reject::Unlearned));
            assert_eq!(w.s.heroes[0].mana, mana);
        } else {
            assert_eq!(outcome(&w, 0, 2), EventKind::Applied);
            let release = w.s.heroes[0].cast.unwrap().finish;
            for (seq, t) in [(3, release - 1), (4, release), (5, release + 1)] {
                submit(&mut w, 0, seq, t, CommandKind::Move(Point::ZERO)).unwrap();
            }
            go(&mut w, release + 1);
            for seq in [3, 4] {
                assert_eq!(outcome(&w, 0, seq), EventKind::Rejected(Reject::Disabled));
            }
            assert_eq!(outcome(&w, 0, 5), EventKind::Applied);
            let f = w.observe(0).unwrap();
            assert_eq!(
                f.events
                    .iter()
                    .filter(|e| e.kind == EventKind::Release(Slot::W) && e.tick == release)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn expired_minion_handle_cannot_hit_a_reused_slot() {
    for n in 0..256 {
        let mut w = game();
        at_pos(&mut w, 2, 0., 0.);
        let p = Point::new(180., 0.);
        let mut unit = state::Unit::blank(Kind::Melee, Team::Red, p, 100);
        unit.hp = 500.;
        unit.max_hp = 500.;
        let id = w.s.units.insert(unit.clone());
        w.rebuild_index();
        let t = 1 + n % 15;
        for (i, cmd) in [
            CommandKind::Attack(id),
            cast_at(Slot::Q, id),
            CommandKind::Smite(id),
        ]
        .into_iter()
        .enumerate()
        {
            submit(&mut w, 2, i as u64 + 1, t, cmd).unwrap();
        }
        go(&mut w, t);
        w.s.units.remove(id).unwrap();
        let other = w.s.units.insert(unit);
        assert_eq!(id.slot, other.slot);
        assert_ne!(id.generation, other.generation);
        if n % 2 == 0 {
            w.s.units.reverse_rows();
        }
        w.rebuild_index();
        go(&mut w, 1);
        for seq in 1..=3 {
            assert_eq!(
                outcome(&w, 2, seq),
                EventKind::Rejected(Reject::InvalidTarget)
            );
        }
        assert_eq!(w.s.units[other].hp, 500.);
    }
}

#[test]
fn simultaneous_alpha_strikes_seeded_arbitration() {
    for pair in [[0u8, 5], [2, 7], [4, 9]] {
        let mut won = [false; 2];
        for seed in 0..16 {
            let mut baseline = None;
            for reverse in [false, true] {
                let [a, b] = pair;
                let mut cfg = Config::combat_fixture(seed);
                cfg.roster = [Champion::MasterYi; 10];
                let mut w = World::new(Route::new(1, 1), cfg).unwrap();
                let x = at_pos(&mut w, a, 0., 0.);
                let y = at_pos(&mut w, b, 200., 0.);
                for id in [a, b] {
                    w.s.heroes[id as usize].rank[0] = 1;
                }
                let mut list = [(a, y), (b, x)];
                if reverse {
                    list.reverse()
                }
                for (seat, target) in list {
                    submit(&mut w, seat, 1, 0, cast_at(Slot::Q, target)).unwrap();
                }
                go(&mut w, 1);
                let results = [outcome(&w, a, 1), outcome(&w, b, 1)];
                assert_eq!(
                    results.iter().filter(|&&e| e == EventKind::Applied).count(),
                    1
                );
                won[usize::from(results[1] == EventKind::Applied)] = true;
                assert_eq!(*baseline.get_or_insert(results), results);
                assert!(results.contains(&EventKind::Applied));
                assert!(results.iter().all(|r| matches!(
                    r,
                    EventKind::Applied | EventKind::Rejected(Reject::InvalidTarget)
                )));
            }
        }
        assert_eq!(won, [true, true]);
    }
}

#[test]
fn release_during_alpha_probe() {
    for (seat, yi) in [(1u8, 7u8), (6, 2), (7, 2)] {
        let mut cfg = Config::combat_fixture(27);
        cfg.roster[yi as usize] = Champion::MasterYi;
        let mut w = game_with_config(cfg);
        let a = at_pos(&mut w, seat, 0., 0.);
        let b = at_pos(&mut w, yi, 200., 0.);
        let delay = at(w
            .rules
            .spell(w.s.heroes[seat as usize].champion, Slot::R)
            .unwrap()
            .cast);
        submit(&mut w, seat, 1, 0, cast_at(Slot::R, b)).unwrap();
        submit(&mut w, yi, 1, delay - 1, cast_at(Slot::Q, a)).unwrap();
        go(&mut w, delay);
        assert_eq!(outcome(&w, yi, 1), EventKind::Applied);
        assert!(w.s.units[b].untargetable > w.tick());
        let hp = w.s.units[b].hp;
        go(&mut w, 1);
        println!(
            "{:?} R at {}: lost {}, dash {}",
            w.s.heroes[seat as usize].champion,
            delay,
            hp - w.s.units[b].hp,
            w.s.heroes[seat as usize].runtime.dash.is_some()
        );
        assert_eq!(outcome(&w, seat, 1), EventKind::Applied);
    }
}

#[test]
fn rejected_cast_during_meditation_probe() {
    for control in [true, false] {
        let mut w = game();
        w.s.heroes[2].rank[2] = 0;
        let cast = |slot| CommandKind::Cast {
            slot,
            point: Point::ZERO,
            target: None,
        };
        submit(&mut w, 2, 1, 0, cast(Slot::W)).unwrap();
        go(&mut w, 1);
        assert!(w.s.heroes[2].runtime.phase.is_some());
        submit(
            &mut w,
            2,
            2,
            1,
            if control {
                CommandKind::Hold
            } else {
                cast(Slot::E)
            },
        )
        .unwrap();
        go(&mut w, 1);
        if control {
            assert_eq!(outcome(&w, 2, 2), EventKind::Applied);
            assert!(w.s.heroes[2].runtime.phase.is_some());
            continue;
        }
        assert_eq!(outcome(&w, 2, 2), EventKind::Rejected(Reject::Unlearned));
        assert!(w.s.heroes[2].runtime.phase.is_some());
    }
}
