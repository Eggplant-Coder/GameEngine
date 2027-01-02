//! The same cases run on the complete draft and on the normal preview pack.
use super::*;
use crate::spells_test::{p3_candidates::scenario, p3_sight::brush_edge};

#[test]
fn authored_vision_contract() {
    let w = full(&[(0, Champion::Veigar)]);
    let d = w.rules.spell(Champion::Veigar, Slot::W).unwrap();
    d.validate("veigar", 2).unwrap();
    assert_eq!(d.value("radius", 1), Some(240.));
    assert_eq!(d.value("sight", 1), Some(240.));
    let mut original = serde_json::to_value(d).unwrap();
    let list = original["effects"].as_array_mut().unwrap();
    list.reverse();
    let n = list
        .iter()
        .position(|r| r["key"] == "telegraph_vision")
        .unwrap();
    list[n]["key"] = "preview_light".into();
    let valid = |v| serde_json::from_value::<Ability>(v).is_ok_and(|a| a.valid("veigar", 2));
    assert!(valid(original.clone()));
    for (field, value) in [
        ("triggers", serde_json::json!(["OnRelease"])),
        ("target", "Owner".into()),
        ("duration_ms", 0.into()),
        ("from", "impact_point".into()),
    ] {
        let mut bad = original.clone();
        bad["effects"][n][field] = value;
        assert!(!valid(bad), "accepted invalid {field}");
    }
    let mut bad = original.clone();
    let mut duplicate = bad["effects"][n].clone();
    duplicate["key"] = "duplicate_light".into();
    bad["effects"].as_array_mut().unwrap().push(duplicate);
    assert!(!valid(bad));
    for radius in [serde_json::Value::Null, 0.into(), (-1).into()] {
        let mut bad = original.clone();
        bad["effects"][n]["basic_effects"][0]["Vision"]["radius"] = radius;
        assert!(!valid(bad));
    }
}

#[test]
fn cast_vision_has_one_deadline_on_either_team() {
    for seat in [0, 5] {
        let mut w = trained(seat, Champion::Veigar);
        let team = Team::of(seat);
        let other = (seat + 5) % 10;
        let caster = at_pos(&mut w, seat, -700., 0.);
        let center = at_pos(&mut w, other, 0., 0.);
        let edge = at_pos(&mut w, other + 1, 240., 0.);
        let out = at_pos(&mut w, other + 2, -241., 0.);
        let hidden = at_pos(&mut w, other + 3, 0., 150.);
        let ally = at_pos(&mut w, seat + 1, 0., -170.);
        for (_, u) in w.s.units.iter_mut() {
            u.sight = 0.;
        }
        w.s.units[hidden].stealth_at = Some(0);
        w.s.units[center].mr = 0.;
        w.rebuild_index();
        assert!(!w.visible(team, &w.s.units[center]));
        let start = w.tick();
        aim(&mut w, seat, Slot::W, 0., 0.);
        assert_eq!(w.s.zones.len(), 1);
        let z = &w.s.zones[0];
        assert_eq!(
            (z.owner, z.center, z.radius, z.until),
            (caster, Point::ZERO, 240., start + 37)
        );
        assert!(matches!(z.kind, state::ZoneKind::Sight));
        assert_eq!(w.s.magic.areas[0].start, z.until);
        let mut digest = Sha256::new();
        let mut hits = Vec::new();
        let mut copy = restored(&w);
        for dt in 0..=39 {
            if dt == 9 || dt == 36 {
                copy = restored(&w);
            }
            let lit = dt < 37;
            for g in [&w, &copy] {
                assert_eq!(g.visible(team, &g.s.units[center]), lit);
                assert_eq!(g.visible(team, &g.s.units[edge]), lit);
                assert!(!g.visible(team, &g.s.units[out]));
                assert!(!g.visible(team, &g.s.units[hidden]));
                assert!(!g.visible(team.opp(), &g.s.units[ally]));
                assert_eq!(
                    g.s.zones
                        .iter()
                        .filter(|z| z.owner == caster && z.until > g.tick())
                        .count(),
                    usize::from(lit)
                );
            }
            go(&mut w, 1);
            go(&mut copy, 1);
            assert_eq!(w.trace(), copy.trace());
            assert_eq!(w.hash(), copy.hash());
            for hit in w
                .trace()
                .iter()
                .filter(|h| h.target == center && h.source == caster)
            {
                hits.push((dt, hit.loss));
            }
            digest.update(
                bincode::serialize(&(
                    dt,
                    lit,
                    w.s.units[center].hp,
                    w.s.heroes[seat as usize].ready,
                    w.s.zones.len(),
                ))
                .unwrap(),
            );
        }
        assert_eq!(hits, [(37, 85.)]);
        assert!(w.s.zones.is_empty());
        println!("P33_TRACE veigar {seat} {:x}", digest.finalize());
    }
}

#[test]
fn brush_visibility_follows_the_point_not_the_caster() {
    let (inside, outside) = brush_edge();
    for dx in [0., 239., 240., 241., 400.] {
        let mut cfg = Config::combat_rift(234);
        cfg.roster[0] = Champion::Veigar;
        let mut w = scenario(cfg);
        let a = at_pos(&mut w, 0, outside.x, outside.y);
        let b = at_pos(&mut w, 5, inside.x, inside.y);
        w.record_sight();
        let sees = |g: &World| g.observe(0).unwrap().units.iter().any(|u| u.id == b);
        assert!(!sees(&w));
        order(&mut w, 0, CommandKind::Learn(Slot::W));
        order(
            &mut w,
            0,
            CommandKind::Cast {
                slot: Slot::W,
                point: inside + Point::new(dx, 0.),
                target: None,
            },
        );
        let mut hits = Vec::new();
        for t in 0..40 {
            go(&mut w, 1);
            if [0, 7, 8, 35, 36, 37, 39].contains(&t) {
                let lit = dx <= 240. && w.tick() < 37;
                assert_eq!(sees(&w), lit, "distance {dx}, tick {}", w.tick());
                assert_eq!(w.validate_target(0, b, true).is_ok(), lit);
            }
            if w.trace()
                .iter()
                .any(|h| h.source == a && h.target == b && h.loss > 0.)
            {
                hits.push(t);
            }
        }
        if dx <= 240. {
            assert_eq!(hits, [37]);
        }
        if dx == 400. {
            assert!(hits.is_empty());
        }
    }
}

#[test]
fn capped_target_and_rejected_cast_do_not_duplicate() {
    let mut w = trained(0, Champion::Veigar);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 950., 0.);
    let center = Point::new(950., 0.);
    let mana = w.s.heroes[0].mana;
    w.s.heroes[0].mana = 0.;
    assert_eq!(
        point(&mut w, 0, Slot::W, 1500., 0.),
        Err(Reject::NoResource)
    );
    assert!(w.s.zones.is_empty() && w.s.magic.areas.is_empty());
    w.s.heroes[0].mana = mana;
    aim(&mut w, 0, Slot::W, 1500., 0.);
    assert_eq!(w.s.zones[0].center, center);
    assert_eq!(w.s.magic.areas[0].point, center);
    go(&mut w, 10);
    assert_eq!(point(&mut w, 0, Slot::W, 0., 300.), Err(Reject::Cooldown));
    assert_eq!(w.s.zones.len(), 1);
    w.settle(vec![Impact::spell(b, a, 20000., DamageType::True)])
        .unwrap();
    assert!(!w.s.units[a].alive());
    go(&mut w, 27);
    assert!(!w.visible(Team::Blue, &w.s.units[b]));
    go(&mut w, 1);
    assert_eq!(
        w.trace()
            .iter()
            .filter(|h| h.source == a && h.target == b)
            .count(),
        1
    );
}

#[test]
fn overlapping_casts_keep_independent_timers() {
    let mut w = full(&[(0, Champion::Veigar), (1, Champion::Veigar)]);
    for seat in [0, 1] {
        at_pos(&mut w, seat, -700., f64::from(seat) * 200.);
        order(&mut w, seat, CommandKind::Learn(Slot::W));
    }
    let id = at_pos(&mut w, 5, 0., 0.);
    for (_, u) in w.s.units.iter_mut() {
        u.sight = 0.;
    }
    w.rebuild_index();
    cast(&mut w, 0, Slot::W, None);
    go(&mut w, 10);
    cast(&mut w, 1, Slot::W, None);
    go(&mut w, 1);
    assert_eq!(w.s.zones.len(), 2);
    check_resume(&mut w, 27);
    assert_eq!(w.s.zones.len(), 1);
    assert!(w.visible(Team::Blue, &w.s.units[id]));
    go(&mut w, 10);
    assert!(!w.visible(Team::Blue, &w.s.units[id]));
}

#[test]
fn two_q_kills_scale_ap_and_w_cooldown() {
    let mut w = trained(0, Champion::Veigar);
    at_pos(&mut w, 0, 0., 0.);
    for i in 5..8 {
        let id = at_pos(&mut w, i, f64::from(i - 5) * 260. + 300., 0.);
        w.s.units[id].hp = 10.;
    }
    aim(&mut w, 0, Slot::Q, 1000., 0.);
    go(&mut w, 30);
    assert_eq!(w.s.heroes[0].kills, 2);
    assert!(w.s.units[w.actor(7)].alive());
    assert_eq!(w.s.heroes[0].permanent_stacks, 14);
    assert_eq!(w.observe(0).unwrap().me.stacks, 14);
    assert_eq!(w.s.heroes[0].ap, 14.);
    w.s.heroes[0].permanent_stacks = 100;
    w.refresh_stats(0);
    let t = w.tick();
    aim(&mut w, 0, Slot::W, 0., 0.);
    assert_eq!(w.s.heroes[0].ready[1], t + at(8. * 0.81));
}
