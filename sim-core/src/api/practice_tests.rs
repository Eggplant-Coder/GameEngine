use super::*;
fn request(s: &mut Session, v: Value) -> Value {
    serde_json::from_slice(&s.request(&serde_json::to_vec(&v).unwrap())).unwrap()
}
fn create(s: &mut Session, practice: bool) -> Route {
    let result = request(
        s,
        json!({"op":"create","map":"Rift","seed":7250,"practice":practice}),
    );
    serde_json::from_value(result["route"].clone()).unwrap()
}
fn tool(s: &mut Session, route: Route, seat: u8, action: Value) -> Value {
    request(
        s,
        json!({"op":"practice","route":route,"seat":seat,"action":action}),
    )
}
#[test]
fn ordinary_and_recorded_routes_reject_practice_without_changing_state() {
    let mut s = Session::default();
    let route = create(&mut s, false);
    let h = s.host.world(route).unwrap().hash();
    let practice = create(&mut s, true);
    for action in [
        json!("LevelUp"),
        json!("Gold"),
        json!({"Teleport":{"x":0,"y":0}}),
    ] {
        assert!(tool(&mut s, route, 2, action)["error"].is_string());
    }
    assert_eq!(s.host.world(route).unwrap().hash(), h);
    for map in ["Rift", "Barrage"] {
        let data = request(
            &mut s,
            json!({"op":"create","seed":1,"map":map,"record":map=="Rift","practice":true}),
        );
        assert!(data["error"].is_string());
    }
    request(&mut s, json!({"op":"close","route":practice}));
    assert!(tool(&mut s, practice, 1, json!("Gold"))["error"].is_string());
}
#[test]
fn practice_grants_real_levels_skill_points_and_gold_to_only_one_seat() {
    let mut s = Session::default();
    let route = create(&mut s, true);
    let before = s.host.world(route).unwrap().observe(2).unwrap();
    assert_eq!(
        tool(&mut s, route, 2, json!("Gold"))["gold"],
        before.me.gold + 1000.
    );
    for level in 2..=18 {
        assert_eq!(tool(&mut s, route, 2, json!("LevelUp"))["level"], level);
    }
    assert_eq!(
        tool(&mut s, route, 2, json!("LevelUp"))["error"],
        "Unavailable"
    );
    let w = s.host.world(route).unwrap();
    assert_eq!(w.s.heroes[2].skill_points, 18);
    assert!(w.s.units[w.actor(2)].max_hp > before.me.max_hp);
    assert_eq!(w.s.heroes[1].level, 1);
    assert_eq!(w.s.heroes[1].gold, 500.);
    assert_eq!(w.tick(), 0);
}
#[test]
fn teleport_cancels_old_movement_and_rebuilds_sight_without_sweeping_the_map() {
    let mut s = Session::default();
    let route = create(&mut s, true);
    let w = s.host.world_mut(route).unwrap();
    let id = w.actor(2);
    w.s.units[id].order = Order::Move(Point::ZERO);
    w.step_ticks(1).unwrap();
    let old = w.hash();
    assert_eq!(
        tool(&mut s, route, 2, json!({"Teleport":{"x":99999,"y":0}}))["error"],
        "InvalidPoint"
    );
    assert!(tool(&mut s, route, 10, json!("Gold"))["error"].is_string());
    assert_eq!(s.host.world(route).unwrap().hash(), old);
    let pos = rift().geo.forts[0].pos;
    let response = tool(&mut s, route, 2, json!({"Teleport":pos}));
    let p: Point = serde_json::from_value(response["pos"].clone()).unwrap();
    let w = s.host.world_mut(route).unwrap();
    let actor = &w.s.units[id];
    assert!(rift().walkable(p, actor.path_radius, actor.team));
    assert_eq!(actor.pos, actor.previous);
    assert_eq!(actor.pos, p);
    assert!(actor.path.points.is_empty());
    assert_eq!(actor.order, Order::Idle);
    assert!(
        w.vision
            .any(Bounds::disc(p, 0.), |candidate| candidate == id)
    );
    w.step_ticks(1).unwrap();
    assert_eq!(w.s.units[id].pos, p);
}
