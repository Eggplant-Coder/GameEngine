use super::{
    p3_candidates::{full, order, reload},
    *,
};
use sha2::{Digest, Sha256};

#[test]
fn shipped_true_and_ordinary_contacts_obey_stealth_and_expiry() {
    for (seat, slot, detect) in [
        (1, Slot::R, Detection::TrueSight),
        (5, Slot::E, Detection::Standard),
        (8, Slot::R, Detection::Standard),
        (9, Slot::R, Detection::TrueSight),
    ] {
        let mut w = game();
        let c = w.s.heroes[seat].champion;
        let d = w.rules.spell(c, slot).unwrap();
        assert!(
            d.effects.iter().flat_map(|e| &e.basic_effects).any(
                |b| matches!(b,BasicEffect::Vision{radius:None,detection,..} if *detection==detect)
            ),
            "{c:?}"
        );
        let team = Team::of(seat as u8);
        let actor = at_pos(&mut w, seat as u8, 0., 0.);
        let b = at_pos(&mut w, if seat < 5 { 5 } else { 0 }, 250., 0.);
        if seat == 1 {
            targeted(&mut w, seat as u8, slot, b);
        } else {
            aim(&mut w, seat as u8, slot, 150., 0.);
        }
        if seat == 9 {
            let release = w.s.heroes[seat].cast.unwrap().finish;
            go(&mut w, release + 1);
        } else if seat != 1 {
            for _ in 0..60 {
                go(&mut w, 1);
                if w.trace().iter().any(|h| h.target == b && h.source == actor) {
                    break;
                }
            }
        }
        assert!(
            w.effects(team, &w.s.units[b], None).revealed > w.tick(),
            "{c:?}"
        );
        w.s.units[b].stealth_at = Some(0);
        assert_eq!(
            w.visible(team, &w.s.units[b]),
            detect == Detection::TrueSight,
            "{c:?}"
        );
        assert_eq!(
            w.validate_target(seat as u8, b, true).is_ok(),
            detect == Detection::TrueSight
        );
    }
}

#[test]
fn interrupted_and_intercepted_bandages_never_grant_sight() {
    use crate::{
        definitions::InterceptPass,
        intercept::{Barrier, Center},
    };
    for intercepted in [false, true] {
        let mut w = full(&[(0, Champion::Amumu)]);
        let a = at_pos(&mut w, 0, 0., 0.);
        let b = at_pos(&mut w, 5, 820., 0.);
        let blocker = at_pos(&mut w, 6, 500., 600.);
        w.s.units[a].sight = 0.;
        w.rebuild_index();
        if intercepted {
            let d = std::sync::Arc::get_mut(&mut w.rules)
                .unwrap()
                .test_spell_mut(Champion::Amumu, Slot::Q);
            d.projectile_mut().unwrap().interception = InterceptPass::Outbound;
            d.index = Some(Box::new(graph::EventIndex::build(d)));
            w.register_barrier(Barrier {
                owner: blocker,
                owner_life: w.s.units[blocker].life,
                center: Center::Fixed(Point::new(380., 0.)),
                radius: 35.,
                start: 0,
                until: 50,
                remaining: 1,
                only: None,
            })
            .unwrap();
        }
        shot(&mut w, 0, Point::new(1000., 0.));
        go(&mut w, 10);
        assert_eq!(w.s.magic.flights.len(), 1);
        if !intercepted {
            w.s.units[a].root = 80;
        }
        let mut hit = false;
        for _ in 0..27 {
            go(&mut w, 1);
            hit |= w.trace().iter().any(|e| e.source == a && e.target == b);
            assert!(!w.visible(Team::Blue, &w.s.units[b]));
            assert!(w.s.heroes[0].runtime.dash.is_none());
        }
        assert_ne!(hit, intercepted);
        assert!(w.s.magic.flights.is_empty());
    }
}

#[test]
fn stationary_brush_monster_and_neighbor_have_distinct_visibility() {
    let (inside, outside) = brush_edge();
    let mut cfg = Config::combat_rift(234);
    cfg.roster[0] = Champion::Amumu;
    let mut w = super::p3_candidates::scenario(cfg);
    at_pos(&mut w, 0, outside.x, outside.y);
    let mut victim = state::Unit::blank(Kind::Monster, Team::Neutral, inside, 80001);
    victim.hp = 2000.;
    victim.max_hp = 2000.;
    victim.radius = 40.;
    let b = w.s.units.insert(victim.clone());
    victim.serial += 1;
    victim.pos = inside + Point::new(-200., 0.);
    victim.previous = victim.pos;
    let other = w.s.units.insert(victim);
    w.rebuild_index();
    assert!(!w.visible(Team::Blue, &w.s.units[b]));
    shot(&mut w, 0, inside);
    for _ in 0..28 {
        go(&mut w, 1);
        if w.s.heroes[0].runtime.dash.is_some() {
            assert!(w.visible(Team::Blue, &w.s.units[b]));
            assert!(!w.dash_reveals(Team::Blue, &w.s.units[other]));
            assert!(!w.dash_reveals(Team::Red, &w.s.units[b]));
            w.s.units[b].life += 1;
            assert!(!w.dash_reveals(Team::Blue, &w.s.units[b]));
            let unit = w.s.units.remove(b).unwrap();
            let reused = w.s.units.insert(unit);
            w.s.units[reused].life -= 1;
            assert_eq!(reused.slot, b.slot);
            assert!(!w.dash_reveals(Team::Blue, &w.s.units[reused]));
            return;
        }
    }
    panic!("no brush contact");
}

#[test]
fn walls_block_only_los_and_do_not_combine_with_unrelated_standard_sight() {
    let nav = rift();
    let (left, right) = (0..295 * 296)
        .find_map(|i| {
            let a = nav.center(i);
            let b = a + Point::new(450., 0.);
            (a.len() < 3300.
                && nav.walkable(a, 50., Team::Blue)
                && nav.walkable(b, 50., Team::Red)
                && (0..=9).all(|i| !nav.brush(a + Point::new(i as f64 * 50., 0.)))
                && !nav.sight(a, b)
                && !nav.sight(b, a))
            .then_some((a, b))
        })
        .unwrap();
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(818)).unwrap();
    let a = at_pos(&mut w, 0, left.x, left.y);
    let b = at_pos(&mut w, 5, right.x, right.y);
    w.s.units[b].stealth_at = Some(0);
    for (center, detection, occlusion) in [
        (right, Detection::Standard, Occlusion::RadiusOnly),
        (left, Detection::TrueSight, Occlusion::LineOfSight),
    ] {
        w.s.zones.push(state::Zone {
            area_cast: None,
            owner: a,
            center,
            until: 8,
            radius: 500.,
            kind: state::ZoneKind::Field(detection, occlusion),
        });
    }
    assert!(!w.visible(Team::Blue, &w.s.units[b]));
    w.s.zones[1].kind = state::ZoneKind::Field(Detection::TrueSight, Occlusion::RadiusOnly);
    assert!(w.visible(Team::Blue, &w.s.units[b]));
    w.s.zones[1].radius = 449.;
    assert!(!w.visible(Team::Blue, &w.s.units[b]));
}

pub(super) fn brush_edge() -> (Point, Point) {
    let nav = rift();
    (0..295 * 296)
        .find_map(|i| {
            let a = nav.center(i);
            let b = a + Point::new(500., 0.);
            (a.len() < 3000.
                && nav.brush(a)
                && !nav.brush(b)
                && nav.walkable(a, 55., Team::Red)
                && nav.walkable(b, 55., Team::Blue)
                && nav.sight(a, b)
                && !nav.sight(b, a))
            .then_some((a, b))
        })
        .unwrap()
}

#[test]
fn rift_query_baseline() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(822)).unwrap();
    let (inside, outside) = brush_edge();
    at_pos(&mut w, 0, outside.x, outside.y);
    at_pos(&mut w, 5, inside.x, inside.y);
    let sample = w.clone();
    for seat in 0..10 {
        order(&mut w, seat, CommandKind::AttackMove(Point::ZERO));
    }
    let mut digest = Sha256::new();
    for _ in 0..120 {
        go(&mut w, 10);
        for seat in [0, 5] {
            digest.update(bincode::serialize(&w.observe(seat).unwrap()).unwrap());
        }
    }
    let w = sample;
    sight::QUERIES.with(|n| n.set(0));
    sight::RAYS.with(|n| n.set(0));
    let mut samples = vec![];
    let mut visible = 0;
    for _ in 0..7 {
        let start = std::time::Instant::now();
        for _ in 0..300 {
            for side in [Team::Blue, Team::Red] {
                for (_, unit) in w.s.units.iter() {
                    visible += usize::from(std::hint::black_box(w.visible(side, unit)));
                }
            }
        }
        samples.push(start.elapsed().as_micros());
    }
    samples.sort_unstable();
    let (queries, rays) = (
        sight::QUERIES.with(|n| n.get()),
        sight::RAYS.with(|n| n.get()),
    );
    println!(
        "SIGHT frames={:x} visible={visible} queries={queries} rays={rays} median_us={}",
        digest.finalize(),
        samples[3]
    );
    assert!(queries > 0 && rays > 0);
}

#[test]
fn ordinary_reveal_cannot_bypass_stealth_or_enable_targeting() {
    let mut w = game();
    let id = at_pos(&mut w, 5, 0., 0.);
    w.s.units[id].revealed_until[0] = 50;
    assert!(w.visible(Team::Blue, &w.s.units[id]));
    w.s.units[id].stealth_at = Some(0);
    assert!(!w.visible(Team::Blue, &w.s.units[id]));
    assert_eq!(w.validate_target(0, id, true), Err(Reject::InvalidTarget));
    assert!(!w.observe(0).unwrap().units.iter().any(|u| u.id == id));
}

fn shot(w: &mut World, seat: u8, point: Point) {
    order(w, seat, CommandKind::Learn(Slot::Q));
    order(
        w,
        seat,
        CommandKind::Cast {
            slot: Slot::Q,
            point,
            target: None,
        },
    );
}
#[test]
fn bandage_reveals_only_its_nonstealthed_target_and_only_while_following() {
    for hidden in [false, true] {
        let mut w = full(&[(0, Champion::Amumu)]);
        let owner = at_pos(&mut w, 0, 0., 0.);
        let target = at_pos(&mut w, 5, 740., 0.);
        let other = at_pos(&mut w, 6, 740., 220.);
        w.s.units[owner].sight = 0.;
        w.s.units[target].stealth_at = hidden.then_some(0);
        w.rebuild_index();
        shot(&mut w, 0, Point::new(1000., 0.));
        go(&mut w, 21);
        assert!(w.s.heroes[0].runtime.dash.is_some());
        assert_eq!(w.visible(Team::Blue, &w.s.units[target]), !hidden);
        assert!(!w.visible(Team::Blue, &w.s.units[other]));
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            g.s.heroes[0].runtime.dash = None;
            assert!(!g.visible(Team::Blue, &g.s.units[target]));
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn unmodified_rift_brush_blocks_only_incoming_sight() {
    let (inside, outside) = brush_edge();
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(781)).unwrap();
    let red = at_pos(&mut w, 5, inside.x, inside.y);
    let blue = at_pos(&mut w, 0, outside.x, outside.y);
    assert!(!w.visible(Team::Blue, &w.s.units[red]));
    assert!(w.visible(Team::Red, &w.s.units[blue]));
    assert_eq!(w.validate_target(0, red, true), Err(Reject::InvalidTarget));
}

// Add the proposed operation to an existing real mark in a private test
// catalog. This fixture does not install or simulate an unprovided champion.
fn marked_world(two: bool) -> World {
    let mut w = if two {
        full(&[(0, Champion::Tristana), (1, Champion::Tristana)])
    } else {
        full(&[(0, Champion::Tristana)])
    };
    let d = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Tristana, Slot::E);
    d.effects.push(serde_json::from_value(serde_json::json!({
        "key":"reveal","from":"launch","triggers":["OnProjectileHit"],"target":"HitTarget","timing":"Once",
        "basic_effects":[{"Vision":{"lifetime":"SourceMark","detection":"TrueSight"}}]
    })).unwrap());
    d.index = Some(Box::new(graph::EventIndex::build(d)));
    at_pos(&mut w, 0, 0., 0.);
    if two {
        at_pos(&mut w, 1, 0., 180.);
    }
    at_pos(&mut w, 5, 390., 0.);
    w
}

#[test]
fn linked_mark_expiry_and_consumption_do_not_extend_or_erase_other_grants() {
    for (two, reverse) in [(false, false), (true, false), (true, true)] {
        let mut w = marked_world(two);
        let b = w.actor(5);
        let owners = if two { 2 } else { 1 };
        for n in 0..owners {
            let seat = if reverse { 1 - n } else { n };
            order(&mut w, seat, CommandKind::Learn(Slot::E));
            p3_candidates::cast(&mut w, seat, Slot::E, Some(b));
        }
        go(&mut w, 24);
        assert_eq!(w.s.effects.marks_on(b).len(), usize::from(owners));
        let expiry = w.s.effects.marks_on(b)[0].until;
        w.s.units[b].stealth_at = Some(0);
        w.s.units[b].revealed_until[0] = expiry + 60;
        assert!(w.visible(Team::Blue, &w.s.units[b]));
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            if two {
                let first =
                    g.s.effects
                        .marks_on(b)
                        .iter()
                        .position(|m| m.owner == g.actor(0))
                        .unwrap();
                g.s.effects.take_mark(b, first);
                assert!(g.visible(Team::Blue, &g.s.units[b]));
                g.s.effects.take_mark(b, 0);
            } else {
                let wait = expiry - g.tick();
                go(g, wait);
            }
            assert!(!g.visible(Team::Blue, &g.s.units[b]));
            assert!(!g.observe(0).unwrap().units.iter().any(|u| u.id == b));
            g.s.units[b].stealth_at = None;
            g.s.units[b].pos = Point::new(4000., 4000.);
            g.rebuild_index();
            assert!(g.visible(Team::Blue, &g.s.units[b]));
        }
        assert_eq!(copy.hash(), w.hash());
    }
}

#[test]
fn timed_true_sight_falls_back_to_standard_and_never_overrides_untargetable() {
    let mut w = game();
    // Modify only a private copy of the existing hit listener.
    let mut c = read_catalog(PACK).unwrap();
    let kit = c.kits.iter_mut().find(|k| k.key == "lux").unwrap();
    let d = &mut kit.spells[4];
    let e = d.effects.iter_mut().find(|e| e.key == "reveal").unwrap();
    e.basic_effects[0] =
        serde_json::from_value(serde_json::json!({"Vision":{"detection":"TrueSight"}})).unwrap();
    d.validate("lux", 4).unwrap();
    crate::duels::install_test_catalog(&mut w, c);
    let a = at_pos(&mut w, 8, 0., 0.);
    let b = at_pos(&mut w, 1, 400., 0.);
    w.s.heroes[8].rank[3] = 1;
    w.s.heroes[8].mana = 500.;
    w.s.units[b].stealth_at = Some(0);
    w.s.units[b].revealed_until[1] = 200;
    assert!(!w.visible(Team::Red, &w.s.units[b]));
    aim(&mut w, 8, Slot::R, 800., 0.);
    let hit = (0..60)
        .find_map(|_| {
            let t = w.tick();
            go(&mut w, 1);
            w.trace()
                .iter()
                .any(|h| h.source == a && h.target == b)
                .then_some(t)
        })
        .unwrap();
    assert!(w.visible(Team::Red, &w.s.units[b]));
    w.s.units[b].untargetable = w.tick() + 2;
    assert!(!w.visible(Team::Red, &w.s.units[b]));
    go(&mut w, 2);
    assert!(w.visible(Team::Red, &w.s.units[b]));
    let wait = hit + ms(1500) - w.tick();
    go(&mut w, wait);
    assert!(!w.visible(Team::Red, &w.s.units[b]));
}

fn spell(c: Champion, slot: Slot) -> serde_json::Value {
    serde_json::to_value(&super::v3_scenarios::submitted(c).spells[slot.index() + 1]).unwrap()
}

#[test]
fn vi_and_xin_reveal_only_the_selected_target_at_the_correct_strength() {
    let mut w = game();
    at_pos(&mut w, 7, 0., 0.);
    let victim = at_pos(&mut w, 0, 450., 0.);
    targeted(&mut w, 7, Slot::R, victim);
    for _ in 0..24 {
        if w.s.heroes[7].runtime.dash.is_some() {
            break;
        }
        go(&mut w, 1);
    }
    assert!(w.s.heroes[7].runtime.dash.is_some());
    w.s.units[victim].stealth_at = Some(0);
    assert!(w.visible(Team::Red, &w.s.units[victim]));
    let mut w = super::v3_scenarios::scene(Champion::XinZhao);
    let near = at_pos(&mut w, 5, 180., 0.);
    let far = at_pos(&mut w, 6, 875., 0.);
    aim(&mut w, 0, Slot::W, 980., 0.);
    go(&mut w, 26);
    assert_eq!(w.effects(Team::Blue, &w.s.units[near], None).revealed, 0);
    assert!(w.effects(Team::Blue, &w.s.units[far], None).revealed > w.tick());
    w.s.units[far].stealth_at = Some(0);
    assert!(!w.visible(Team::Blue, &w.s.units[far]));
}

#[test]
fn ordinary_reveal_outlives_a_true_mark_without_leaking_last_seen_or_events() {
    let mut w = marked_world(false);
    let b = w.actor(5);
    order(&mut w, 0, CommandKind::Learn(Slot::E));
    p3_candidates::cast(&mut w, 0, Slot::E, Some(b));
    go(&mut w, 24);
    w.s.units[b].stealth_at = Some(0);
    w.s.units[b].revealed_until[0] = 90;
    w.record_sight();
    let known = w.s.last_seen[0][5].unwrap().hp;
    let known_items = w.s.enemy_inventory[5];
    w.s.effects.take_mark(b, 0);
    let n = w.observe(0).unwrap().events.len();
    w.s.units[b].hp -= 10.;
    w.s.heroes[5].items[0] = 1036;
    w.emit(EventKind::Gold, b, None, 100.);
    w.record_sight();
    let f = w.observe(0).unwrap();
    assert_eq!(n, f.events.len());
    assert_eq!(f.last_seen.iter().find(|m| m.seat == 5).unwrap().hp, known);
    assert_eq!(w.s.enemy_inventory[5], known_items);
    assert_eq!(w.validate_target(0, b, true), Err(Reject::InvalidTarget));
    assert!(w.observe(5).unwrap().units.iter().any(|u| u.id == b));
}

#[test]
fn true_grant_is_bound_to_one_team_generation_and_life() {
    let mut w = World::new(Route::new(1, 1), Config::combat_fixture(123)).unwrap();
    let mut v = state::Unit::blank(Kind::Monster, Team::Neutral, Point::ZERO, 1111);
    v.hp = 300.;
    v.max_hp = 300.;
    v.stealth_at = Some(0);
    let id = w.s.units.insert(v);
    sight::grant(
        &mut w.s.sight_sources,
        id,
        &mut w.s.units[id],
        Team::Blue,
        Detection::TrueSight,
        10,
    );
    assert!(w.visible(Team::Blue, &w.s.units[id]));
    assert!(!w.visible(Team::Red, &w.s.units[id]));
    w.s.units[id].life += 1;
    assert!(!w.visible(Team::Blue, &w.s.units[id]));
    assert!(World::restore(w.route(), &w.snapshot().unwrap()).is_err());
    let mut old = w.s.units.remove(id).unwrap();
    old.life -= 1;
    let reused = w.s.units.insert(old);
    assert_eq!(id.slot, reused.slot);
    assert!(!w.visible(Team::Blue, &w.s.units[reused]));
}

#[test]
fn ls14_rejects_old_unrecoverable_observation_state_and_wrong_rules() {
    let w = World::new(Route::new(1, 1), Config::combat_fixture(28)).unwrap();
    let good = w.snapshot().unwrap();
    assert_eq!(&good[..4], b"LS14");
    for magic in [b"LS12", b"LS13"] {
        let mut old = good.clone();
        old[..4].copy_from_slice(magic);
        assert!(matches!(
            World::restore(w.route(), &old),
            Err(Reject::WrongVersion)
        ));
    }
    let mut wrong = good;
    wrong[4..8].copy_from_slice(&version::R.saturating_sub(1).to_le_bytes());
    assert!(matches!(
        World::restore(w.route(), &wrong),
        Err(Reject::WrongVersion)
    ));
}

#[test]
fn source_dash_requires_one_local_host_and_no_ground_parameters() {
    let mut q = spell(Champion::Amumu, Slot::Q);
    let mut r = q["effects"].as_array_mut().unwrap().pop().unwrap();
    r["basic_effects"] =
        serde_json::json!([{"Vision":{"lifetime":"SourceDash","detection":"Standard"}}]);
    q["effects"].as_array_mut().unwrap().insert(0, r);
    let d: Ability = serde_json::from_value(q.clone()).unwrap();
    d.validate("amumu", 1).unwrap();
    for case in 0..11 {
        let mut x = q.clone();
        let effects = x["effects"].as_array_mut().unwrap();
        match case {
            0 => effects[0]["basic_effects"][0]["Vision"]["radius"] = 200.into(),
            1 => effects[0]["basic_effects"][0]["Vision"]["occlusion"] = "RadiusOnly".into(),
            2 => effects[0]["basic_effects"][0]["Vision"]["lifetime"] = "SourceMark".into(),
            3 => effects[0]["duration_ms"] = 400.into(),
            4 => effects[0]["target"] = "Ground".into(),
            5 => {
                effects.pop();
            }
            6 => {
                let mut d = effects.last().unwrap().clone();
                d["key"] = "second_dash".into();
                effects.push(d);
            }
            7 => effects[0]["from"] = "unknown".into(),
            8 => {
                let mut d = effects[0].clone();
                d["key"] = "duplicate".into();
                effects.push(d);
            }
            9 => {
                let mut d = effects[0].clone();
                d["key"] = "old".into();
                d["basic_effects"] = serde_json::json!([{"Control":{"kind":"RevealDuringDash"}}]);
                effects.push(d);
            }
            _ => effects[0]["basic_effects"][0]["Vision"]["lifetime"] = serde_json::Value::Null,
        }
        let d: Ability = serde_json::from_value(x).unwrap();
        assert!(graph::EventIndex::compile_spell(&d).is_err(), "case {case}");
    }
}

#[test]
fn ground_modes_keep_radius_required_but_make_line_of_sight_optional() {
    let mut e = spell(Champion::Nasus, Slot::E);
    e["effects"][1]["basic_effects"][0]["Vision"] =
        serde_json::json!({"radius":200,"occlusion":"LineOfSight","detection":"TrueSight"});
    let d: Ability = serde_json::from_value(e.clone()).unwrap();
    d.validate("nasus", 3).unwrap();
    for radius in [serde_json::Value::Null, 0.into(), (-10).into()] {
        e["effects"][1]["basic_effects"][0]["Vision"]["radius"] = radius;
        let d: Ability = serde_json::from_value(e.clone()).unwrap();
        assert!(d.validate("nasus", 3).is_err());
    }
    let d = super::v3_scenarios::submitted(Champion::Gragas);
    assert!(graph::EventIndex::build(&d.spells[4]).incomplete);
}

#[test]
fn field_modes_are_local_to_one_source_and_survive_restore() {
    let (inside, outside) = brush_edge();
    for (mode, detect, hidden, origin, expected) in [
        ("RadiusOnly", "Standard", false, outside, true),
        ("LineOfSight", "Standard", false, outside, false),
        ("LineOfSight", "TrueSight", true, outside, false),
        ("LineOfSight", "Standard", false, inside, true),
        ("LineOfSight", "Standard", true, inside, false),
        ("LineOfSight", "TrueSight", true, inside, true),
        ("RadiusOnly", "TrueSight", true, outside, true),
    ] {
        let mut cfg = Config::combat_rift(491);
        cfg.roster[0] = Champion::Nasus;
        let mut w = super::p3_candidates::scenario(cfg);
        let def = std::sync::Arc::get_mut(&mut w.rules)
            .unwrap()
            .test_spell_mut(Champion::Nasus, Slot::E);
        let mut e = spell(Champion::Nasus, Slot::E);
        e["effects"][1]["basic_effects"][0]["Vision"] =
            serde_json::json!({"radius":550,"occlusion":mode,"detection":detect});
        *def = serde_json::from_value(e).unwrap();
        def.index = Some(Box::new(graph::EventIndex::build(def)));
        let a = at_pos(&mut w, 0, outside.x, outside.y);
        let b = at_pos(&mut w, 5, inside.x, inside.y);
        w.s.units[a].sight = 0.;
        w.s.units[b].stealth_at = hidden.then_some(0);
        w.rebuild_index();
        order(&mut w, 0, CommandKind::Learn(Slot::E));
        order(
            &mut w,
            0,
            CommandKind::Cast {
                slot: Slot::E,
                point: origin,
                target: None,
            },
        );
        go(&mut w, 9);
        if hidden {
            w.s.units[b].revealed_until[0] = 100;
        }
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            sight::RAYS.with(|n| n.set(0));
            assert_eq!(
                g.visible(Team::Blue, &g.s.units[b]),
                expected,
                "{mode} {detect} {hidden}"
            );
            if mode == "RadiusOnly" {
                assert_eq!(sight::RAYS.with(|n| n.get()), 0);
            }
            assert_eq!(g.validate_target(0, b, true).is_ok(), expected);
            assert_eq!(
                g.observe(0).unwrap().units.iter().any(|u| u.id == b),
                expected
            );
            go(g, 75);
            assert!(!g.visible(Team::Blue, &g.s.units[b]));
        }
        assert_eq!(copy.hash(), w.hash());
    }
}
