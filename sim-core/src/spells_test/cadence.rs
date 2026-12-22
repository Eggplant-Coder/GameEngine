//! Tick-boundary regressions for V2. Check the actual settlement trace, not
//! just the number of scheduled deadlines.
use super::*;

#[test]
fn attack_two_per_second_quantizes_each_interval_independently() {
    let mut w = game();
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 300., 0.);
    let u = &mut w.s.units[a];
    u.attack_speed = 2.;
    u.windup = 0.25;
    u.order = Order::Attack(b);
    let mut started = vec![];
    for t in 0..100 {
        go(&mut w, 1);
        if let Some(swing) = w.s.units[a].swing
            && swing.finish == t + 8
        {
            started.push(t)
        }
    }
    assert_eq!(started, [0, 16, 32, 48, 64, 80, 96]);
}

#[test]
fn liandry_six_pulses_including_endpoint_and_replay() {
    let mut w = game();
    let caster = at_pos(&mut w, 9, 0., 0.);
    let victim = at_pos(&mut w, 0, 300., 0.);
    w.s.heroes[9].items[0] = 6653;
    w.refresh_stats(9);
    go(&mut w, 17);
    let start = w.tick();
    w.settle(vec![Impact::spell(caster, victim, 100., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.s.effects.periodic.len(), 1);
    let mut times = vec![];
    let mut copy = None;
    for dt in 0..=110 {
        if dt == 46 {
            copy = Some(World::restore(w.route(), &w.snapshot().unwrap()).unwrap())
        }
        go(&mut w, 1);
        if let Some(ref mut b) = copy {
            go(b, 1);
            assert_eq!(b.trace(), w.trace());
        }
        for e in w
            .trace()
            .iter()
            .filter(|e| e.source == caster && e.target == victim)
        {
            assert_eq!(e.loss, 50.);
            times.push(w.tick() - 1 - start);
        }
        if dt == 91 {
            assert!(w.s.effects.periodic.is_empty())
        }
    }
    assert_eq!(times, [16, 31, 46, 61, 76, 91]);
    assert_eq!(w.hash(), copy.unwrap().hash());
}

#[test]
fn refresh_at_exact_deadline_preserves_phase_and_no_duplicate_hits() {
    let mut w = game();
    let (a, b) = (w.actor(0), w.actor(5));
    let mut times = vec![];
    for t in 0..=125 {
        if [0, 16, 31].contains(&t) {
            w.pulse(
                a,
                b,
                crate::periodic::Effect::Torment(crate::catalog::School::Magic),
                10.,
                [0.5, 0.5, 3.],
            );
        }
        go(&mut w, 1);
        for e in w.trace().iter().filter(|e| e.target == b) {
            times.push((t, e.event_id))
        }
    }
    assert_eq!(
        times.iter().map(|x| x.0).collect::<Vec<_>>(),
        [16, 31, 46, 61, 76, 91, 107, 122]
    );
    assert!(times.windows(2).all(|pair| pair[0].1 < pair[1].1));
    assert!(w.s.effects.periodic.is_empty());
}

#[test]
fn ground_pulse_starts_immediately_and_excludes_expiry() {
    let mut w = game();
    let mage = at_pos(&mut w, 9, 0., 0.);
    let target = at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 9, Slot::W, 400., 0.);
    let mut times = vec![];
    for t in 0..=170 {
        go(&mut w, 1);
        for _ in w
            .trace()
            .iter()
            .filter(|e| e.target == target && e.source == mage)
        {
            times.push(t)
        }
    }
    assert_eq!(times, [8, 24, 39, 54, 69, 84, 99, 115, 130, 145]);
}

#[test]
fn bleed_last_pulse_survives_mark_retirement() {
    let mut w = game();
    let a = at_pos(&mut w, 6, 0., 0.);
    let v = at_pos(&mut w, 0, 180., 0.);
    basic(&mut w, a, v);
    let mut times = vec![];
    for t in 0..=160 {
        go(&mut w, 1);
        for _ in w.trace().iter().filter(|e| e.target == v && e.source == a) {
            times.push(t)
        }
    }
    assert_eq!(times, [38, 76, 114, 152]);
    assert!(w.s.effects.marks_on(v).is_empty());
}

#[test]
fn refresh_in_tail_preserves_next_deadline_even_when_it_was_outside_the_old_window() {
    let mut w = game();
    let (a, b) = (w.actor(0), w.actor(5));
    let mut times = vec![];
    for t in 0..=200 {
        // First refresh extends the window to 3.33s. The next pulse at 3.5s
        // becomes eligible only if we keep the phase until the second refresh.
        if [0, 10, 98].contains(&t) {
            w.pulse(
                a,
                b,
                crate::periodic::Effect::Torment(crate::catalog::School::Magic),
                10.,
                [0.5, 0.5, 3.],
            );
        }
        if t == 97 {
            w = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
        }
        go(&mut w, 1);
        for _ in w.trace().iter().filter(|e| e.target == b) {
            times.push(t)
        }
    }
    assert_eq!(
        times,
        [16, 31, 46, 61, 76, 91, 107, 122, 137, 152, 167, 182]
    );
    assert!(w.s.effects.periodic.is_empty());
}

#[test]
fn haste_is_applied_before_rounding_and_tenacity_floor_is_in_ms() {
    let mut w = game();
    w.s.heroes[0].items[0] = 3067; // 10 ability haste
    aim(&mut w, 0, Slot::W, 0., 0.);
    // 18 seconds * 100 / 110, rounded once. Rounding the 18s first would give 497.
    assert_eq!(w.s.heroes[0].ready[1], 496);
    let id = w.actor(0);
    let u = &mut w.s.units[id];
    u.item_tenacity = 0.9;
    assert_eq!(u.control(0, sec(1)), ms(300));
    assert_eq!(u.control(0, ms(150)), ms(150));
}

#[test]
fn queued_potions_heal_thirty_times_each_at_their_own_phase() {
    let mut w = game();
    let id = at_pos(&mut w, 0, 0., 0.);
    w.s.units[id].hp = 1000.;
    go(&mut w, 7);
    let start = w.tick();
    let mut base = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let mut times = vec![];
    let mut delta = 0.;
    for t in 0..=sec(30) + 1 {
        if t == 0 || t == 127 {
            w.s.heroes[0].items[0] = 2003;
            w.use_item(0, 0, Point::ZERO).unwrap();
        }
        go(&mut w, 1);
        go(&mut base, 1);
        let next = w.s.units[id].hp - base.s.units[id].hp;
        if next > delta + 0.01 {
            assert!((next - delta - 4.).abs() < 1e-6);
            times.push(w.tick() - 1 - start);
            delta = next;
        }
    }
    assert_eq!(times, (1..=60).map(|n| ms(n * 500)).collect::<Vec<_>>());
    assert!((delta - 240.).abs() < 1e-6);
    assert!(w.s.effects.potions[0].is_none());
}

#[test]
fn recharge_deadlines_and_hud_do_not_accumulate_rounding() {
    let mut w = game();
    let b = &mut w.s.heroes[2].buffs;
    b.smites = 0;
    b.smite_next_ms = 90_000;
    w.s.tick = sec(90) - 1;
    w.crest_effects();
    assert_eq!(w.s.heroes[2].buffs.smites, 0);
    w.s.tick += 1;
    w.crest_effects();
    assert_eq!(w.s.heroes[2].buffs.smites, 1);
    assert_eq!(w.observe(2).unwrap().me.smite_next, sec(180));
    w.s.tick = sec(180);
    w.crest_effects();
    assert_eq!(w.s.heroes[2].buffs.smites, 2);
    assert_eq!(w.observe(2).unwrap().me.smite_next, 0);
}

#[test]
fn catalog_rejects_periods_shorter_than_a_world_tick() {
    let mut c = read_catalog(PACK).unwrap();
    c.lane.fountain_period = 0.;
    assert!(!c.valid());
    c.lane.fountain_period = DT;
    assert!(c.valid());
    c.objectives.void_tick = 0.032;
    assert!(!c.valid());
    c.objectives.void_tick = DT;
    assert!(c.valid());
    let kit = c.kits.iter().position(|k| k.key == "morgana").unwrap();
    c.kits[kit].spells[2].area.as_mut().unwrap().interval_ms = 10;
    assert!(!c.valid());
}
