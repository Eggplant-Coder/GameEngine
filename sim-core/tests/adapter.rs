use serde_json::{Value, json};
use sim_core::*;
fn ask(s: &mut Session, o: Value) -> Value {
    serde_json::from_slice(&s.request(&serde_json::to_vec(&o).unwrap())).unwrap()
}
#[test]
fn bridge_cannot_read_the_other_team() {
    let mut ses = Session::default();
    let key = ses.host.create(Config::rift(75)).unwrap();
    let before = ses.host.world(key).unwrap().hash();
    let a = ask(
        &mut ses,
        json!({"op":"team","route":key,"team":"Red","mask":1007}),
    );
    assert!(a["actors"][0].is_null() && a["actors"][5].is_object());
    assert!(
        a["shared"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["team"] == "Red")
    );
    let b = ask(
        &mut ses,
        json!({"op":"team","route":key,"team":"Neutral","mask":1023}),
    );
    assert_eq!(b["error"], "BadSeat");
    assert_eq!(before, ses.host.world(key).unwrap().hash());
}

#[test]
fn match_trace_keeps_every_tick_without_altering_the_simulation() {
    let mut s = Session::default();
    let make = |s: &mut Session| {
        ask(s, json!({"op":"create","map":"Barrage","seed":817}))["route"].clone()
    };
    let a = make(&mut s);
    let b = make(&mut s);
    let c = make(&mut s);
    let observe = |s: &mut Session, r: &Value| ask(s, json!({"op":"trace","route":r}));
    let step =
        |s: &mut Session, r: &Value, n: u32| ask(s, json!({"op":"step","route":r,"ticks":n}));
    let hash = |s: &mut Session, r: &Value| ask(s, json!({"op":"hash","route":r}))["hash"].clone();
    assert_eq!(observe(&mut s, &a)["ticks"], 0);
    assert_eq!(observe(&mut s, &b)["contacts"], 0);
    assert_eq!(step(&mut s, &a, 720)["tick"], 720);
    for i in 1..=90 {
        assert_eq!(step(&mut s, &b, 8)["tick"], i * 8);
    }
    step(&mut s, &c, 720);
    let x = observe(&mut s, &a);
    assert_eq!(x, observe(&mut s, &b));
    assert_eq!(x, observe(&mut s, &a));
    assert_eq!(x["ticks"], 720);
    assert!(x["contacts"].as_u64().unwrap() > 0);
    assert!(x["events"][0].as_u64().unwrap() > 0 && x["events"][1].as_u64().unwrap() > 0);
    assert_eq!(x["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(hash(&mut s, &a), hash(&mut s, &c));
    assert_eq!(observe(&mut s, &c)["error"], "Past");
    let new = ask(&mut s, json!({"op":"reset","route":a,"seed":837}))["route"].clone();
    assert_eq!(observe(&mut s, &a)["error"], "StaleWorld");
    assert_eq!(observe(&mut s, &new)["ticks"], 0);
    assert_ne!(x["sha256"], observe(&mut s, &new)["sha256"]);
}
