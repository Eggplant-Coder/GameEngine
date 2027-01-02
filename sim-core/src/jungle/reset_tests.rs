use super::*;

fn input(w: &mut World, kind: CommandKind, ticks: u32) {
    let seat = 1;
    let seq = w.last_sequence(seat).unwrap() + 1;
    w.submit(
        w.seat(seat).unwrap(),
        Command {
            seat,
            kind,
            route: w.route(),
            tick: w.tick(),
            seq,
        },
    )
    .unwrap();
    assert_eq!(w.step_ticks(ticks), Ok(ticks));
}

fn new_raptors() -> (World, usize, Point) {
    let mut cfg = Config::rift(7250);
    cfg.roster.swap(1, 6);
    cfg.roster.swap(3, 8);
    cfg.roster.swap(4, 9);
    let mut w = World::new(Route::new(1, 1), cfg).unwrap();
    let site = rift()
        .geo
        .camps
        .iter()
        .position(|c| c.id == "order-raptors")
        .unwrap();
    let point = rift().geo.camps[site].members[0].pos;
    input(&mut w, CommandKind::Buy(1103), 4);
    input(&mut w, CommandKind::Move(point), 1704);
    (w, site, point)
}

fn camp(w: &World, site: usize) -> &CampState {
    &w.s.battle.as_ref().unwrap().jungle.camps[site]
}

fn pull_and_return(pull: Point, expected: u32) {
    let (mut w, site, point) = new_raptors();
    let members = camp(&w, site).members.clone();
    assert_eq!(members.len(), 6);
    let big = members[0].id;
    assert_eq!(w.s.units[big].monster, Some(Raptor));
    input(&mut w, CommandKind::Ward(point), 4);
    input(&mut w, CommandKind::Attack(big), 52);
    input(&mut w, CommandKind::Move(pull), 1);
    let mut first = None;
    let mut ended = None;
    let mut resume = None;
    for _ in 1..708 {
        let t = w.tick();
        if t == 1918 {
            resume = Some(World::restore(w.route(), &w.snapshot().unwrap()).unwrap());
        }
        if let Some(copy) = &mut resume {
            copy.step_ticks(1).unwrap();
        }
        w.step_ticks(1).unwrap();
        if let Some(start) = camp(&w, site).reset {
            first.get_or_insert(start);
        } else if first.is_some() {
            ended.get_or_insert(t);
        }
    }
    assert_eq!(first, Some(expected));
    assert_eq!(ended, Some(expected + at(w.rules.jungle.soft_time)));
    assert_eq!(w.hash(), resume.unwrap().hash());
    let offset = members
        .iter()
        .map(|m| w.s.units[m.id].pos.distance(m.home))
        .fold(0., f64::max);
    input(&mut w, CommandKind::Move(Point::new(750., 4300.)), 404);
    input(&mut w, CommandKind::Move(point), 384);
    assert_eq!(w.tick(), 3260);
    let vi = w.actor(1);
    input(&mut w, CommandKind::Attack(big), 1);
    let mut counter = 0;
    for _ in 1..484 {
        w.step_ticks(1).unwrap();
        counter += w
            .trace()
            .iter()
            .filter(|e| e.source == big && e.target == vi && e.loss > 0.)
            .count();
    }
    let u = &w.s.units[big];
    println!(
        "seed=7250 pull={pull:?} reset={first:?} ended={ended:?} offset={offset:.5} counter={counter} hp={}",
        u.hp
    );
    assert!(ended.is_some() && offset <= 0.1 && counter > 0 && u.hp < u.max_hp);
}
#[test]
fn vi_outbound_pull_releases_every_bird() {
    pull_and_return(Point::new(1850., 3620.), 1879)
}
#[test]
fn vi_control_pull_releases_every_bird() {
    pull_and_return(Point::new(2700., 2400.), 1881)
}

#[test]
fn occupied_home_cannot_pin_a_hard_reset_forever() {
    let (mut w, site, _) = new_raptors();
    let t = w.tick();
    let m = camp(&w, site).members[5];
    let block = w.actor(1);
    let u = &mut w.s.units[block];
    u.pos = m.home;
    u.previous = m.home;
    u.order = Order::Idle;
    let other = m.home + Point::new(-80., 0.);
    let v = &mut w.s.units[m.id];
    v.pos = rift().reachable(other, v.path_radius, v.team);
    v.previous = v.pos;
    w.s.battle.as_mut().unwrap().jungle.camps[site].reset = Some(t);
    w.rebuild_index();
    w.step_ticks(sec(12)).unwrap();
    assert!(camp(&w, site).reset.is_none());
    assert!(w.s.units[m.id].pos.distance(m.home) <= 0.1);
}

#[test]
fn inaccessible_monster_has_a_bounded_reset_even_if_roots_prevent_walking() {
    let (mut w, site, _) = new_raptors();
    let t = w.tick();
    let m = camp(&w, site).members[1];
    let u = &mut w.s.units[m.id];
    u.pos = rift().reachable(m.home + Point::new(215., 0.), u.path_radius, u.team);
    u.previous = u.pos;
    u.root = t + sec(30);
    w.s.battle.as_mut().unwrap().jungle.camps[site].reset = Some(t);
    w.step_ticks(sec(14)).unwrap();
    assert!(camp(&w, site).reset.is_none());
    assert_eq!(w.s.units[m.id].pos, m.home);
}
