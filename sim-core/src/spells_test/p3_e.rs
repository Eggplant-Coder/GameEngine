use super::{
    p3_candidates::{full, order, reload},
    v3_scenarios::submitted,
    *,
};

fn field() -> Ability {
    submitted(Champion::Nasus).spells[3].clone()
}

#[test]
fn real_brush_hidden_targets_take_ground_damage_without_granting_target_lock() {
    let nav = rift();
    let foe = (0..295 * 296)
        .map(|i| nav.center(i))
        .find(|&p| {
            let at = |dx| p + Point::new(dx, 0.);
            p.len() < 3300.
                && nav.brush(p)
                && nav.walkable(p, 50., Team::Red)
                && nav.brush(at(150.))
                && nav.sight(at(150.), p)
                && !nav.brush(at(300.))
                && nav.walkable(at(300.), 0., Team::Blue)
                && !nav.brush(at(550.))
                && nav.walkable(at(550.), 50., Team::Blue)
                && nav.sight(p, at(550.))
                && !nav.sight(at(550.), p)
        })
        .expect("a walkable brush edge in the Rift");
    for distance in [0., 150., 200., 201., 300., 550.] {
        let mut cfg = Config::rift(233);
        cfg.roster[0] = Champion::Nasus;
        let mut w = crate::candidate::full_world(cfg).unwrap();
        let a = at_pos(&mut w, 0, foe.x + 550., foe.y);
        let b = at_pos(&mut w, 5, foe.x, foe.y);
        w.record_sight();
        let seen = |g: &World| g.observe(0).unwrap().units.iter().any(|u| u.id == b);
        assert!(!seen(&w));
        order(&mut w, 0, CommandKind::Learn(Slot::E));
        order(
            &mut w,
            0,
            CommandKind::Cast {
                slot: Slot::E,
                point: foe + Point::new(distance, 0.),
                target: None,
            },
        );
        let mut damage = vec![];
        for t in 0..=168 {
            go(&mut w, 1);
            let visible = distance <= 200. && (8..83).contains(&t);
            if [7, 8, 15, 16, 47, 77, 82, 83, 84, 91, 92, 107, 138, 168].contains(&t) {
                assert_eq!(seen(&w), visible, "d={distance} after {t}");
                if !visible {
                    let cmd = Command {
                        route: w.route(),
                        seat: 0,
                        tick: w.tick(),
                        seq: 3,
                        kind: CommandKind::Attack(b),
                    };
                    assert_eq!(
                        w.submit(w.seat(0).unwrap(), cmd),
                        Err(Reject::InvalidTarget)
                    );
                }
            }
            if t == 16 {
                assert_eq!(w.s.units[b].shred > 0., distance <= 400.);
            }
            for h in w.trace().iter().filter(|h| h.source == a && h.target == b) {
                assert!(h.loss > 0.);
                damage.push(t);
            }
        }
        if distance <= 400. {
            assert_eq!(damage, [16, 47, 77, 107, 138, 168]);
        } else {
            assert!(damage.is_empty());
        }
    }
}

#[test]
fn delayed_field_does_not_change_r002_query_area_sight() {
    let mut w = game();
    at_pos(&mut w, 4, 0., 0.);
    aim(&mut w, 4, Slot::R, 300., 0.);
    go(&mut w, ms(250) + 1);
    let a = w.rules.spell(Champion::Leona, Slot::R).unwrap();
    let sight = a
        .listeners(None, &[Trigger::OnRelease])
        .find(|d| matches!(d.basic_effects[0], BasicEffect::Vision { .. }))
        .unwrap();
    assert_eq!(w.s.zones[0].until, ms(250) + ms(625) + sight.duration());
}

#[test]
fn binds_release_and_delayed_area_by_source_and_operation() {
    let mut e = field();
    assert!(
        e.validate_legacy("nasus", 3)
            .unwrap_err()
            .contains("CreateArea.delay_ms")
    );
    e.validate("nasus", 3).unwrap();
    assert!(!e.stats.contains_key("sight"));
    assert_eq!(e.stat("sight", 1), 200.);
    let mut old = e.clone();
    old.stats.insert("sight".into(), vec![200.]);
    assert!(!old.valid("nasus", 3));
    e.effects[0].key = "ground_zone".into();
    for x in &mut e.effects[2..] {
        x.from = Some("ground_zone".into());
    }
    e.effects.reverse();
    e.validate("soraka", 3).unwrap();
    assert!(!e.valid("nasus", 4));
}

#[test]
fn malformed_field_cannot_lose_an_operation_or_mix_clocks() {
    let original = serde_json::to_value(field()).unwrap();
    for case in 0..20 {
        let mut x = original.clone();
        let ops = &mut x["effects"];
        match case {
            0 => ops[0]["basic_effects"][0]["CreateArea"]["delay_ms"] = 99999999.into(),
            1 => ops[0]["basic_effects"][0]["CreateArea"]["interval_ms"] = 0.into(),
            2 => ops[0]["basic_effects"][0]["CreateArea"]["radius"] = (-1).into(),
            3 => ops[1]["duration_ms"] = 0.into(),
            4 => ops[1]["basic_effects"][0]["Vision"]["radius"] = 0.into(),
            5 => ops[1]["from"] = "field".into(),
            6 => ops[2]["from"] = "vision".into(),
            7 => ops[3]["triggers"][0] = "OnAreaStart".into(),
            8 => {
                ops[4]["basic_effects"][0]["ModifyStat"]["scaling"]["refresh_while_in_area"] =
                    false.into()
            }
            9 => ops[4]["stacking"]["scope"] = "Target".into(),
            10 => ops[3]["basic_effects"][0]["Damage"]["amount"]["ad"] = 1.into(),
            11 => {
                ops[2]["basic_effects"][0]["Damage"]["amount"]["by_rank"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            12 => ops[1]["target"] = "Owner".into(),
            13 => ops[0]["basic_effects"][0]["CreateArea"]["anchor"] = "FollowOwner".into(),
            14 => ops[0]["basic_effects"][0]["CreateArea"]["first_pulse_ms"] = 0.into(),
            15 => {
                ops.as_array_mut().unwrap().remove(3);
            }
            16 => {
                let copy = ops[4]["basic_effects"][0].clone();
                ops[4]["basic_effects"].as_array_mut().unwrap().push(copy);
            }
            17 => x["stats"]["range"] = serde_json::json!([0]),
            18 => ops[4]["basic_effects"][0]["ModifyStat"]["values"][2] = 1.4.into(),
            _ => ops[1]["basic_effects"][0]["Vision"]["lifetime"] = "SourceArea".into(),
        }
        let a: Ability = serde_json::from_value(x).unwrap();
        assert!(a.validate("nasus", 3).is_err(), "case {case}");
    }
}

fn drop_field(w: &mut World, seat: u8) {
    order(w, seat, CommandKind::Learn(Slot::E));
    order(
        w,
        seat,
        CommandKind::Cast {
            slot: Slot::E,
            point: Point::new(400., 0.),
            target: None,
        },
    );
}

#[test]
fn release_sight_precedes_damage_and_expires_independently() {
    let mut w = full(&[(0, Champion::Nasus)]);
    let owner = at_pos(&mut w, 0, 0., 0.);
    let inner = at_pos(&mut w, 5, 400., 0.);
    let outer = at_pos(&mut w, 6, 710., 0.);
    w.s.units[owner].sight = 0.;
    w.s.units[inner].mr = 0.;
    w.s.units[outer].mr = 0.;
    w.rebuild_index();
    drop_field(&mut w, 0);
    let mut damage = Vec::new();
    for t in 0..=169 {
        let mut copy = (t == 168).then(|| reload(&w));
        go(&mut w, 1);
        if let Some(g) = &mut copy {
            go(g, 1);
            assert_eq!(w.hash(), g.hash());
            assert_eq!(g.trace().iter().filter(|h| h.target == inner).count(), 1);
        }
        let sight = w.s.zones.iter().any(|z| z.owner == owner && z.until > t);
        assert_eq!(sight, (8..84).contains(&t), "processing tick {t}");
        assert_eq!(
            w.visible(Team::Blue, &w.s.units[inner]),
            (8..83).contains(&t),
            "next boundary {}",
            w.tick()
        );
        assert!(!w.visible(Team::Blue, &w.s.units[outer]));
        for id in [inner, outer] {
            for hit in w
                .trace()
                .iter()
                .filter(|hit| hit.target == id && hit.source == owner)
            {
                assert_eq!(hit.loss, if t == 16 { 50. } else { 10. });
                if id == inner {
                    damage.push(t);
                }
            }
        }
        if (16..168).contains(&t) {
            assert_eq!(w.s.units[outer].shred, 0.30);
        }
    }
    assert_eq!(damage, [16, 47, 77, 107, 138, 168]);
    assert_eq!(w.s.magic.areas.len(), 0);
}

#[test]
fn leaving_reentering_and_two_casters_refresh_only_their_own_shred() {
    let mut w = full(&[(0, Champion::Nasus), (1, Champion::Nasus)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 1, 0., 200.);
    let id = at_pos(&mut w, 5, 400., 0.);
    drop_field(&mut w, 0);
    go(&mut w, 1);
    drop_field(&mut w, 1);
    go(&mut w, 17);
    let expiry = |g: &World, owner| {
        g.s.effects
            .timed
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|e| e.source == owner && e.kind == Status::Shred)
            .map(|e| e.until)
            .collect::<Vec<_>>()
    };
    for src in [a, b] {
        assert_eq!(expiry(&w, src), [17 + ms(1000)]);
    }
    at_pos(&mut w, 5, 1100., 0.);
    go(&mut w, 10);
    for src in [a, b] {
        assert_eq!(expiry(&w, src), [17 + ms(1000)]);
    }
    at_pos(&mut w, 5, 400., 0.);
    go(&mut w, 1);
    for src in [a, b] {
        assert_eq!(expiry(&w, src), [28 + ms(1000)]);
    }
    assert_eq!(w.s.units[id].shred, 0.30);
    at_pos(&mut w, 5, 1100., 0.);
    go(&mut w, ms(1000));
    assert_eq!(w.s.units[id].shred, 0.);
    assert!(expiry(&w, a).is_empty() && expiry(&w, b).is_empty());
}
