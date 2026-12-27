//! Single-world spell contracts for the pre-refactor audit.
//! Expected values are independent of the live catalog. See docs/SKILL_REVIEW.md.
//! game() supplies level 11, rank 1, 5000 HP, and ample mana. Isolate one
//! interaction per case; use the settlement trace so regeneration cannot mask a hit.
use super::*;
use crate::{spellbook::MarkKind, state::Unit};

fn duel(seat: u8, distance: f64) -> (World, EntityId, EntityId) {
    let mut w = game();
    let a = at_pos(&mut w, seat, 0., 0.);
    let b = at_pos(&mut w, if seat < 5 { 5 } else { 0 }, distance, 0.);
    (w, a, b)
}

#[track_caller]
fn close(got: f64, expected: f64) {
    assert!(
        (got - expected).abs() < 1e-6,
        "expected {expected}, got {got}"
    );
}

fn hits(w: &mut World, src: EntityId, dst: EntityId, ticks: u32) -> Vec<(u32, f64)> {
    let mut log = vec![];
    for _ in 0..ticks {
        let t = w.tick();
        go(w, 1);
        log.extend(
            w.trace()
                .iter()
                .filter(|e| e.source == src && e.target == dst && e.loss > 0.)
                .map(|e| (t, e.loss)),
        );
    }
    log
}

fn losses(log: &[(u32, f64)], expected: &[f64]) {
    assert_eq!(log.len(), expected.len(), "contacts {log:?}");
    for ((_, actual), wanted) in log.iter().zip(expected) {
        close(*actual, *wanted);
    }
}

fn creep(w: &mut World, team: Team, x: f64, y: f64) -> EntityId {
    let mut u = Unit::blank(Kind::Melee, team, Point::new(x, y), 12345);
    u.radius = 48.;
    u.hp = 2000.;
    u.max_hp = u.hp;
    u.armor = 0.;
    u.mr = 0.;
    let id = w.s.units.insert(u);
    w.rebuild_index();
    id
}

mod ashe {
    use super::*;

    #[test]
    fn p_frost_slow_level_endpoints_refresh_without_adding() {
        for (level, slow) in [(1, 0.20), (18, 0.30)] {
            let (mut w, a, b) = duel(0, 420.);
            w.s.heroes[0].level = level;
            basic(&mut w, a, b);
            close(w.s.units[b].slow, slow);
            go(&mut w, 10);
            basic(&mut w, a, b);
            close(w.s.units[b].slow, slow);
            assert_eq!(w.s.units[b].slow_until, 10 + sec(2));
        }
    }

    #[test]
    fn q_four_stacks_one_attack_five_arrows_one_on_hit() {
        let (mut w, a, b) = duel(0, 400.);
        w.s.heroes[0].focus = 3;
        assert_eq!(point(&mut w, 0, Slot::Q, 0., 0.), Err(Reject::NoResource));
        w.s.heroes[0].focus = 4;
        w.s.heroes[0].on_hit = 10.;
        w.s.units[a].ad = 100.;
        aim(&mut w, 0, Slot::Q, 0., 0.);
        assert_eq!(w.s.heroes[0].q_until, sec(6));
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 29);
        losses(&log, &[32., 22., 22., 22., 22.]);
    }

    #[test]
    fn w_all_ranks_fan_count_and_one_contact_per_cast() {
        for rank in 1..=5 {
            let (mut w, a, b) = duel(0, 230.);
            w.s.heroes[0].rank[1] = rank;
            w.s.heroes[0].bonus_ad = 25.;
            aim(&mut w, 0, Slot::W, 800., 0.);
            go(&mut w, 9);
            assert_eq!(w.s.shots.len(), 6 + usize::from(rank));
            losses(&hits(&mut w, a, b, 24), &[85. + 35. * f64::from(rank - 1)]);
            assert!(matches!(
                w.s.units[b].slow_curve,
                SlowCurve::Amplified { .. }
            ));
        }
    }

    #[test]
    fn e_grants_temporary_vision_without_damage_or_extra_charge() {
        let (mut w, a, b) = duel(0, 1900.);
        w.s.heroes[0].e_charges = 1;
        assert!(!w.visible(Team::Blue, &w.s.units[b]));
        aim(&mut w, 0, Slot::E, 1900., 0.);
        assert!(hits(&mut w, a, b, 60).is_empty());
        assert!(w.visible(Team::Blue, &w.s.units[b]));
        assert_eq!(w.s.heroes[0].e_charges, 0);
        go(&mut w, sec(5));
        assert!(!w.visible(Team::Blue, &w.s.units[b]));
        assert_eq!(
            point(&mut w, 0, Slot::E, 1900., 0.),
            Err(Reject::NoResource)
        );
    }

    #[test]
    fn r_passes_minion_and_only_stuns_primary() {
        let (mut w, a, b) = duel(0, 850.);
        let other = at_pos(&mut w, 6, 850., 300.);
        let m = creep(&mut w, Team::Red, 250., 0.);
        w.s.heroes[0].ap = 100.;
        aim(&mut w, 0, Slot::R, 2000., 0.);
        let log = hits(&mut w, a, b, 30);
        losses(&log, &[320.]);
        assert_eq!(w.s.units[b].stunned, log[0].0 + sec(1));
        assert_eq!(w.s.units[other].stunned, 0);
        assert!(w.s.units[other].slow_until > w.tick());
        close(w.s.units[m].hp, 2000.);
    }
}

mod garen {
    use super::*;

    #[test]
    fn p_minion_does_not_break_regeneration_but_champion_does() {
        let (mut w, a, b) = duel(1, 350.);
        let m = creep(&mut w, Team::Red, 650., 0.);
        basic(&mut w, m, a);
        assert_eq!(w.s.heroes[1].passive_until, 0);
        go(&mut w, 1);
        basic(&mut w, b, a);
        assert_eq!(w.s.heroes[1].passive_until, 1 + sec(8));
    }

    #[test]
    fn q_silence_is_applied_by_attack_not_activation() {
        let (mut w, a, b) = duel(1, 140.);
        w.s.units[a].ad = 100.;
        w.s.units[a].attacks_at = 200;
        aim(&mut w, 1, Slot::Q, 0., 0.);
        assert_eq!(w.s.units[a].attacks_at, 0);
        assert_eq!(w.s.units[b].silence, 0);
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 18);
        losses(&log, &[180.]);
        assert_eq!(w.s.units[b].silence, log[0].0 + ms(1500));
    }

    #[test]
    fn w_short_defenses_end_before_damage_reduction() {
        let (mut w, a, _) = duel(1, 200.);
        w.s.heroes[1].bonus_hp = 500.;
        aim(&mut w, 1, Slot::W, 0., 0.);
        close(w.s.units[a].shield, 155.);
        assert_eq!(w.s.units[a].tenacity_until, ms(750));
        go(&mut w, ms(750) + 1);
        close(w.s.units[a].shield, 0.);
        close(w.s.units[a].reduction, 0.25);
        go(&mut w, sec(4));
        close(w.s.units[a].reduction, 0.);
    }

    #[test]
    fn e_nearest_bonus_and_shred_only_after_six_contacts() {
        let (mut w, a, b) = duel(1, 160.);
        let c = at_pos(&mut w, 6, -270., 0.);
        w.s.units[a].ad = 100.;
        aim(&mut w, 1, Slot::E, 0., 0.);
        let mut count = 0;
        for _ in 0..sec(3) {
            go(&mut w, 1);
            if w.trace().iter().any(|e| e.target == b) {
                count += 1;
                let damage = |id| w.trace().iter().find(|e| e.target == id).unwrap().loss;
                close(damage(b), 55.);
                close(damage(c), 44.);
                close(w.s.units[b].shred, if count < 6 { 0. } else { 0.25 });
                if count == 6 {
                    return;
                }
            }
        }
        panic!("fewer than six hits");
    }

    #[test]
    fn r_true_damage_scales_with_missing_health_not_max_hp() {
        for (rank, base, ratio) in [(1, 125., 0.25), (2, 200., 0.30), (3, 275., 0.35)] {
            let (mut w, a, b) = duel(1, 210.);
            w.s.units[b].hp = 4000.;
            w.s.units[b].mr = 500.;
            w.s.units[b].armor = 500.;
            w.s.heroes[1].rank[3] = rank;
            targeted(&mut w, 1, Slot::R, b);
            let log = hits(&mut w, a, b, 15);
            losses(&log, &[base + ratio * 1000.]);
        }
    }
}

mod master_yi {
    use super::*;
    #[test]
    fn p_fourth_attack_generates_exactly_one_half_ad_echo() {
        let (mut w, a, b) = duel(2, 180.);
        w.s.units[a].ad = 120.;
        for _ in 0..3 {
            basic(&mut w, a, b);
        }
        assert!(hits(&mut w, a, b, 8).is_empty());
        basic(&mut w, a, b);
        losses(&hits(&mut w, a, b, 16), &[60.]);
    }

    #[test]
    fn q_single_victim_four_marks_60_percent_total_ad_per_primary() {
        let (mut w, a, b) = duel(2, 440.);
        w.s.units[a].ad = 100.;
        targeted(&mut w, 2, Slot::Q, b);
        assert!(w.validate_target(5, a, true).is_err());
        let log = hits(&mut w, a, b, 40);
        let mut values: Vec<_> = log.iter().map(|e| e.1).collect();
        values.sort_by(f64::total_cmp);
        assert_eq!(values, [20., 20., 20., 80.]);
        assert!(w.validate_target(5, a, true).is_ok());
    }

    #[test]
    fn w_first_half_second_reduces_more_then_channels_and_heals() {
        let (mut w, a, b) = duel(2, 170.);
        w.s.units[a].hp = 2000.;
        aim(&mut w, 2, Slot::W, 0., 0.);
        let attack = |w: &mut World| {
            let before = w.s.units[a].hp;
            w.settle(vec![Impact::basic(b, a, 100.)]).unwrap();
            before - w.s.units[a].hp
        };
        close(attack(&mut w), 30.);
        go(&mut w, ms(500) + 1);
        assert!(w.s.units[a].hp > 1990.);
        close(attack(&mut w), 55.);
        go(&mut w, sec(1));
        assert!(w.s.heroes[2].runtime.stacks >= 1);
    }

    #[test]
    fn e_bonus_true_damage_ignores_armor_then_expires() {
        let (mut w, a, b) = duel(2, 180.);
        w.s.heroes[2].bonus_ad = 100.;
        w.s.units[b].armor = 100.;
        aim(&mut w, 2, Slot::E, 0., 0.);
        basic(&mut w, a, b);
        close(5000. - w.s.units[b].hp, 5. + 55.);
        go(&mut w, sec(5) + 1);
        let hp = w.s.units[b].hp;
        basic(&mut w, a, b);
        close(hp - w.s.units[b].hp, 5.);
    }

    #[test]
    fn r_champion_kill_reduces_remaining_basic_cooldowns_only() {
        let (mut w, a, b) = duel(2, 180.);
        go(&mut w, 11);
        aim(&mut w, 2, Slot::R, 0., 0.);
        let ult = w.s.heroes[2].ready[3];
        w.s.heroes[2].ready[..3].copy_from_slice(&[112, 62, 42]);
        w.settle(vec![Impact::spell(a, b, 8000., DamageType::True)])
            .unwrap();
        assert_eq!(w.s.heroes[2].ready, [42, 27, 21, ult]);
        assert!(w.s.heroes[2].runtime.ultimate >= 11 + sec(14));
    }
}

mod ahri {
    use super::*;

    #[test]
    fn p_ninth_minion_kill_heals_and_resets_fragment_count() {
        let (mut w, a, _) = duel(3, 450.);
        w.s.heroes[3].level = 1;
        w.s.heroes[3].ap = 100.;
        w.s.units[a].hp = 2000.;
        for n in 1..=9 {
            let target = creep(&mut w, Team::Red, 500., n as f64 * 150.);
            w.settle(vec![Impact::basic(a, target, 3000.)]).unwrap();
            close(w.s.units[a].hp, if n == 9 { 2055. } else { 2000. });
        }
        assert_eq!(w.s.heroes[3].runtime.stacks, 0);
    }

    #[test]
    fn q_outbound_magic_return_true_scale_once_per_pass() {
        let (mut w, a, b) = duel(3, 430.);
        w.s.heroes[3].ap = 100.;
        w.s.units[b].mr = 100.;
        aim(&mut w, 3, Slot::Q, 900., 0.);
        losses(&hits(&mut w, a, b, 68), &[42.5, 85.]);
    }

    #[test]
    fn w_three_flames_repeats_use_forty_percent() {
        let (mut w, a, b) = duel(3, 430.);
        w.s.heroes[3].ap = 100.;
        aim(&mut w, 3, Slot::W, 0., 0.);
        let log = hits(&mut w, a, b, 40);
        let mut values: Vec<_> = log.iter().map(|e| e.1).collect();
        values.sort_by(f64::total_cmp);
        assert_eq!(values, [32., 32., 80.]);
    }

    #[test]
    fn e_first_target_walks_towards_caster_no_pierce() {
        let (mut w, a, b) = duel(3, 530.);
        let c = at_pos(&mut w, 6, 810., 0.);
        w.s.heroes[3].ap = 100.;
        aim(&mut w, 3, Slot::E, 1000., 0.);
        let log = hits(&mut w, a, b, 29);
        losses(&log, &[165.]);
        assert!(w.s.units[b].pos.x < 530.);
        assert_eq!(w.s.units[b].charm, Some((a, log[0].0 + ms(1200))));
        close(w.s.units[c].hp, 5000.);
    }

    #[test]
    fn r_first_dash_one_bolt_each_at_most_three_targets() {
        let (mut w, a, _) = duel(3, 690.);
        at_pos(&mut w, 6, 760., 180.);
        at_pos(&mut w, 7, 720., -180.);
        at_pos(&mut w, 8, 975., 0.);
        aim(&mut w, 3, Slot::R, 500., 0.);
        let mut victims = vec![];
        for _ in 0..35 {
            go(&mut w, 1);
            for e in w.trace().iter().filter(|e| e.source == a) {
                assert!(!victims.contains(&e.target));
                victims.push(e.target);
                close(e.loss, 75.);
            }
        }
        assert_eq!(victims.len(), 3);
        close(w.s.units[a].pos.x, 500.);
        assert_eq!(w.s.heroes[3].runtime.recasts, 2);
    }
}

mod leona {
    use super::*;

    #[test]
    fn p_only_ally_can_consume_sunlight_once() {
        let (mut w, a, b) = duel(4, 230.);
        let ally = w.actor(0);
        aim(&mut w, 4, Slot::R, 230., 0.);
        go(&mut w, 36);
        let hp = w.s.units[b].hp;
        basic(&mut w, a, b);
        basic(&mut w, ally, b);
        basic(&mut w, ally, b);
        close(hp - w.s.units[b].hp, 30. + 102.);
    }

    #[test]
    fn q_stun_and_ap_damage_require_attack() {
        let (mut w, a, b) = duel(4, 160.);
        w.s.units[a].ad = 100.;
        w.s.heroes[4].ap = 100.;
        aim(&mut w, 4, Slot::Q, 0., 0.);
        go(&mut w, 2);
        close(w.s.units[b].hp, 5000.);
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 24);
        close(log.iter().map(|p| p.1).sum(), 140.);
        assert_eq!(w.s.units[b].stunned, log[0].0 + sec(1));
    }

    #[test]
    fn w_burst_extends_defenses_only_when_it_connects() {
        for (distance, connected) in [(320., true), (720., false)] {
            let (mut w, a, b) = duel(4, distance);
            let base = w.s.units[a].armor;
            aim(&mut w, 4, Slot::W, 0., 0.);
            let log = hits(&mut w, a, b, sec(3) + 1);
            if connected {
                losses(&log, &[55.]);
            } else {
                assert!(log.is_empty());
            }
            assert_eq!(w.s.units[a].armor > base, connected);
            go(&mut w, sec(3) + 1);
            close(w.s.units[a].armor, base);
        }
    }

    #[test]
    fn e_hits_both_but_follows_only_last_champion() {
        let (mut w, a, b) = duel(4, 250.);
        let last = at_pos(&mut w, 6, 690., 0.);
        aim(&mut w, 4, Slot::E, 900., 0.);
        losses(&hits(&mut w, a, b, 24), &[50.]);
        assert_eq!(w.s.units[b].root, 0);
        assert!(w.s.units[last].root > w.tick());
        go(&mut w, 16);
        assert!(w.s.units[a].pos.x > 600.);
    }

    #[test]
    fn r_center_stuns_outer_ring_only_slows() {
        let (mut w, a, b) = duel(4, 550.);
        let c = at_pos(&mut w, 6, 550., 250.);
        let outside = at_pos(&mut w, 7, 550., 500.);
        aim(&mut w, 4, Slot::R, 550., 0.);
        let log = hits(&mut w, a, b, 33);
        losses(&log, &[150.]);
        assert_eq!(w.s.units[b].stunned, log[0].0 + ms(1750));
        close(w.s.units[c].slow, 0.80);
        assert_eq!(w.s.units[c].stunned, 0);
        close(w.s.units[outside].hp, 5000.);
    }
}

mod wiki_v3 {
    use super::*;

    #[test]
    fn leona_e_rechecks_follow_distance_when_the_sword_expires() {
        for (distance, follow) in [(3000., true), (3001., false)] {
            let (mut w, a, b) = duel(4, 300.);
            aim(&mut w, 4, Slot::E, 900., 0.);
            go(&mut w, ms(250) + 7);
            assert!(w.s.units[b].hp < 5000.);
            assert_eq!(w.s.units[b].root, 0);
            at_pos(&mut w, 5, distance, 0.);
            go(&mut w, 10);
            assert_eq!(w.s.units[b].root > w.tick(), follow);
            assert_eq!(w.s.units[a].pos.x > 0., follow);
        }
    }

    #[test]
    fn vi_r_stops_chasing_beyond_the_estimated_limit() {
        let (mut w, a, b) = duel(7, 720.);
        targeted(&mut w, 7, Slot::R, b);
        go(&mut w, ms(250) + 2);
        assert!(w.s.heroes[7].runtime.dash.is_some());
        let x = w.s.units[a].pos.x;
        at_pos(&mut w, 0, x + 1501., 0.);
        go(&mut w, 1);
        assert!(w.s.heroes[7].runtime.dash.is_none());
        close(w.s.units[a].pos.x, x);
        close(w.s.units[b].hp, 5000.);
    }

    #[test]
    fn ahri_orb_returns_with_wiki_acceleration() {
        let (mut w, owner, _) = duel(3, 2100.);
        aim(&mut w, 3, Slot::Q, 900., 0.);
        for _ in 0..35 {
            go(&mut w, 1);
            if w.s.shots.iter().any(|p| p.owner == owner && p.speed == 60.) {
                go(&mut w, 1);
                let orb = w.s.shots.iter().find(|p| p.owner == owner).unwrap();
                close(orb.speed, 60. + 1900. * DT);
                return;
            }
        }
        panic!("orb never returned");
    }

    #[test]
    fn ahri_w_delays_unprioritized_targets_until_400ms() {
        let (mut w, _, _) = duel(3, 2100.);
        let b = creep(&mut w, Team::Red, 315., 0.);
        aim(&mut w, 3, Slot::W, 0., 0.);
        go(&mut w, ms(400));
        assert!(w.s.magic.flights.is_empty());
        go(&mut w, 1);
        assert_eq!(
            w.s.magic
                .flights
                .iter()
                .filter(|(_, f)| f.homing.is_some_and(|p| p.0 == b))
                .count(),
            3
        );
    }

    #[test]
    fn ahri_w_prioritizes_last_released_attack_for_three_seconds_only() {
        for age in [0, sec(3) + 1] {
            let (mut w, a, _) = duel(3, 2100.);
            let minion = creep(&mut w, Team::Red, 315., 0.);
            w.s.units[a].order = Order::Attack(minion);
            go(&mut w, 25);
            w.s.units[a].order = Order::Idle;
            if age > 0 {
                go(&mut w, age);
            }
            aim(&mut w, 3, Slot::W, 0., 0.);
            go(&mut w, ms(250) + 1);
            assert_eq!(
                w.s.magic.flights.iter().count(),
                if age == 0 { 3 } else { 0 }
            );
        }
    }

    #[test]
    fn leona_r_uses_center_distance_for_both_rings() {
        let (mut w, _, center) = duel(4, 550.);
        let other = at_pos(&mut w, 6, 550., 176.);
        let outside = at_pos(&mut w, 7, 550., 326.);
        w.s.units[center].pos.y = 175.;
        w.s.units[center].radius = 48.;
        w.s.units[other].radius = 90.;
        w.rebuild_index();
        aim(&mut w, 4, Slot::R, 550., 0.);
        go(&mut w, 32);
        assert!(w.s.units[center].stunned > w.tick());
        assert_eq!(w.s.units[other].stunned, 0);
        close(w.s.units[other].slow, 0.8);
        close(w.s.units[outside].hp, 5000.);
    }

    #[test]
    fn ezreal_r_trail_is_distinct_from_collision_width() {
        let (mut w, owner, _) = duel(5, 2000.);
        aim(&mut w, 5, Slot::R, 2000., 0.);
        go(&mut w, 39);
        let shot = w.s.shots.iter().find(|p| p.owner == owner).unwrap();
        close(shot.radius, 160.);
        let zone = w.s.zones.iter().find(|z| z.owner == owner).unwrap();
        close(zone.radius, 650.);
        close(shot.left + shot.pos.x, 25000.);
    }
}

mod ezreal {
    use super::*;
    #[test]
    fn p_each_enemy_grants_one_stack_capped_at_five_then_expires() {
        let (mut w, a, _) = duel(5, 250.);
        for i in 1..=4 {
            at_pos(&mut w, i, 250. + f64::from(i) * 240., 0.);
        }
        creep(&mut w, Team::Blue, 1500., 0.);
        let old = w.s.units[a].attack_speed;
        aim(&mut w, 5, Slot::R, 2300., 0.);
        go(&mut w, 65);
        assert_eq!(w.s.heroes[5].runtime.stacks, 5);
        assert!(w.s.units[a].attack_speed > old);
        go(&mut w, sec(6));
        assert_eq!(w.s.heroes[5].runtime.stacks, 0);
        close(w.s.units[a].attack_speed, old);
    }

    #[test]
    fn q_only_first_unit_takes_damage_and_all_four_cooldowns_refund() {
        let (mut w, a, b) = duel(5, 470.);
        let c = at_pos(&mut w, 1, 740., 0.);
        w.s.units[a].ad = 100.;
        w.s.heroes[5].ap = 100.;
        w.s.heroes[5].ready = [0, 250, 310, 450];
        aim(&mut w, 5, Slot::Q, 1100., 0.);
        let ready = w.s.heroes[5].ready;
        losses(&hits(&mut w, a, b, 28), &[190.]);
        close(w.s.units[c].hp, 5000.);
        assert_eq!(w.s.heroes[5].ready, ready.map(|cd| cd - ms(1500)));
    }

    #[test]
    fn w_mark_has_no_initial_damage_and_only_one_detonation() {
        let (mut w, a, b) = duel(5, 350.);
        w.s.heroes[5].bonus_ad = 100.;
        w.s.heroes[5].ap = 100.;
        aim(&mut w, 5, Slot::W, 880., 0.);
        go(&mut w, 30);
        close(w.s.units[b].hp, 5000.);
        let mana = w.s.heroes[5].mana;
        basic(&mut w, a, b);
        basic(&mut w, a, b);
        close(5000. - w.s.units[b].hp, 80. + 115. + 100. + 20.);
        close(w.s.heroes[5].mana, mana);
    }

    #[test]
    fn e_targets_marked_champion_over_nearer_enemy() {
        let (mut w, a, b) = duel(5, 980.);
        aim(&mut w, 5, Slot::W, 1150., 0.);
        go(&mut w, 38);
        let near = at_pos(&mut w, 1, 475., 200.);
        aim(&mut w, 5, Slot::E, 1000., 0.);
        let log = hits(&mut w, a, b, 28);
        close(log.iter().map(|e| e.1).sum(), 80. + 80.);
        close(w.s.units[a].pos.x, 475.);
        close(w.s.units[near].hp, 5000.);
    }

    #[test]
    fn r_penetrates_minion_and_hits_champions_for_full_damage() {
        let (mut w, a, b) = duel(5, 1200.);
        let m = creep(&mut w, Team::Blue, 350., 0.);
        w.s.heroes[5].rank[3] = 3;
        w.s.heroes[5].ap = 100.;
        w.s.heroes[5].bonus_ad = 100.;
        aim(&mut w, 5, Slot::R, 2500., 0.);
        losses(&hits(&mut w, a, b, 65), &[850. + 110. + 120.]);
        close(w.s.units[m].hp, 2000. - 300. - 100. - 110.);
    }
}

mod darius {
    use super::*;

    #[test]
    fn p_one_stack_four_pulses_total_25_percent_bonus_ad() {
        let (mut w, a, b) = duel(6, 160.);
        w.s.heroes[6].bonus_ad = 80.;
        w.s.heroes[6].level = 1;
        basic(&mut w, a, b);
        let log = hits(&mut w, a, b, 160);
        losses(&log, &[8.25; 4]);
        assert_eq!(
            log.iter().map(|h| h.0).collect::<Vec<_>>(),
            [38, 76, 114, 152]
        );
        assert!(w.s.effects.marks_on(b).is_empty());
    }

    #[test]
    fn q_inner_handle_no_bleed_blade_bleeds_once() {
        let (mut w, a, inner) = duel(6, 155.);
        let outer = at_pos(&mut w, 1, 415., 0.);
        w.s.units[a].ad = 100.;
        aim(&mut w, 6, Slot::Q, 0., 0.);
        go(&mut w, ms(750));
        close(w.s.units[inner].hp, 5000.);
        go(&mut w, 1);
        close(5000. - w.s.units[inner].hp, 52.5);
        close(5000. - w.s.units[outer].hp, 150.);
        assert!(w.mark_index(a, inner, MarkKind::Bleed).is_none());
        assert!(w.mark_index(a, outer, MarkKind::Bleed).is_some());
    }

    #[test]
    fn w_empowered_basic_slows_and_consumes_once() {
        let (mut w, a, b) = duel(6, 180.);
        w.s.units[a].ad = 100.;
        aim(&mut w, 6, Slot::W, 0., 0.);
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 22);
        losses(&log, &[140.]);
        close(w.s.units[b].slow, 0.9);
        assert_eq!(w.s.units[b].slow_until, log[0].0 + sec(1));
        assert!(w.s.heroes[6].runtime.empowered.is_none());
    }

    #[test]
    fn e_only_front_is_pulled_and_no_direct_damage() {
        let (mut w, a, b) = duel(6, 455.);
        let behind = at_pos(&mut w, 1, -240., 0.);
        aim(&mut w, 6, Slot::E, 700., 0.);
        assert!(hits(&mut w, a, b, 21).is_empty());
        assert!(w.s.units[b].pos.x < 200.);
        close(w.s.units[b].slow, 0.4);
        close(w.s.units[behind].pos.x, -240.);
        assert_eq!(w.s.units[behind].slow_until, 0);
    }

    #[test]
    fn r_two_stacks_multiply_base_and_bonus_ad_despite_resists() {
        let (mut w, a, b) = duel(6, 280.);
        w.s.heroes[6].bonus_ad = 100.;
        w.s.units[b].armor = 300.;
        w.s.units[b].mr = 300.;
        basic(&mut w, a, b);
        basic(&mut w, a, b);
        targeted(&mut w, 6, Slot::R, b);
        losses(&hits(&mut w, a, b, 20), &[280.]);
    }
}

mod vi {
    use super::*;

    #[test]
    fn p_ability_grants_ten_percent_max_health_and_w_refunds_four_seconds() {
        let (mut w, a, b) = duel(7, 190.);
        w.s.heroes[7].e_charges = 1;
        aim(&mut w, 7, Slot::E, 0., 0.);
        w.s.units[a].order = Order::Attack(b);
        go(&mut w, 22);
        w.s.units[a].order = Order::Idle;
        close(w.s.units[a].shield, 500.);
        let end = w.s.heroes[7].passive_until;
        basic(&mut w, a, b);
        basic(&mut w, a, b);
        assert_eq!(w.s.heroes[7].passive_until, end - sec(4));
        go(&mut w, sec(3));
        close(w.s.units[a].shield, 0.);
    }

    #[test]
    fn q_max_charge_stops_on_first_champion() {
        let (mut w, a, b) = duel(7, 390.);
        let second = at_pos(&mut w, 1, 655., 0.);
        aim(&mut w, 7, Slot::Q, 1000., 0.);
        go(&mut w, ms(1250));
        aim(&mut w, 7, Slot::Q, 1000., 0.);
        losses(&hits(&mut w, a, b, 20), &[100.]);
        assert!(w.s.units[a].pos.x < 390.);
        close(w.s.units[second].hp, 5000.);
    }

    #[test]
    fn w_counter_is_per_victim_and_only_third_hit_consumes() {
        let (mut w, a, b) = duel(7, 180.);
        let c = at_pos(&mut w, 1, -180., 0.);
        basic(&mut w, a, b);
        basic(&mut w, a, c);
        basic(&mut w, a, b);
        close(w.s.units[b].shred, 0.);
        basic(&mut w, a, b);
        close(w.s.units[b].hp, 5000. - 30. - 200.);
        close(w.s.units[b].shred, 0.2);
        assert_eq!(w.s.units[b].shred_until, sec(4));
        assert!(w.mark_index(a, b, MarkKind::Dent).is_none());
        assert!(w.mark_index(a, c, MarkKind::Dent).is_some());
    }

    #[test]
    fn e_charged_punch_hits_primary_and_cone_but_not_behind() {
        let (mut w, a, b) = duel(7, 170.);
        let c = at_pos(&mut w, 1, 420., 0.);
        let back = at_pos(&mut w, 2, -300., 0.);
        w.s.units[a].ad = 100.;
        w.s.heroes[7].ap = 50.;
        w.s.heroes[7].e_charges = 2;
        aim(&mut w, 7, Slot::E, 0., 0.);
        w.s.units[a].order = Order::Attack(b);
        go(&mut w, ms(500));
        close(w.s.units[b].hp, 4830.);
        close(w.s.units[c].hp, 4830.);
        close(w.s.units[back].hp, 5000.);
        assert_eq!(w.s.heroes[7].e_charges, 1);
    }

    #[test]
    fn r_path_hits_once_before_main_target() {
        let (mut w, a, b) = duel(7, 720.);
        let c = at_pos(&mut w, 1, 350., 0.);
        targeted(&mut w, 7, Slot::R, b);
        let mut log = vec![];
        for _ in 0..82 {
            go(&mut w, 1);
            for e in w.trace().iter().filter(|e| e.source == a) {
                log.push(e.target);
            }
        }
        assert_eq!(log, [c, b]);
        assert!(w.s.units[c].pos.y.abs() > 100.);
    }
}

mod lux {
    use super::*;
    #[test]
    fn p_unconsumed_mark_expires_and_cannot_deal_late_damage() {
        let (mut w, a, b) = duel(8, 410.);
        aim(&mut w, 8, Slot::Q, 900., 0.);
        go(&mut w, 30);
        assert!(w.mark_index(a, b, MarkKind::Illumination).is_some());
        go(&mut w, sec(6));
        let hp = w.s.units[b].hp;
        basic(&mut w, a, b);
        close(hp - w.s.units[b].hp, 10.);
    }

    #[test]
    fn q_two_roots_have_separate_hit_times_third_untouched() {
        let (mut w, a, b) = duel(8, 330.);
        let c = at_pos(&mut w, 1, 660., 0.);
        let d = at_pos(&mut w, 2, 975., 0.);
        w.s.heroes[8].ap = 100.;
        aim(&mut w, 8, Slot::Q, 1200., 0.);
        let mut struck = vec![];
        for _ in 0..43 {
            let t = w.tick();
            go(&mut w, 1);
            for e in w.trace().iter().filter(|e| e.source == a) {
                close(e.loss, 155.);
                assert_eq!(w.s.units[e.target].root, t + sec(2));
                struck.push(e.target);
            }
        }
        assert_eq!(struck, [b, c]);
        assert_eq!(w.s.units[d].root, 0);
        close(w.s.units[d].hp, 5000.);
    }

    #[test]
    fn w_outbound_and_return_stack_twice_never_grant_to_enemies() {
        let (mut w, a, b) = duel(8, 720.);
        let ally = at_pos(&mut w, 9, 480., 0.);
        w.s.heroes[8].ap = 100.;
        aim(&mut w, 8, Slot::W, 1150., 0.);
        go(&mut w, 18);
        close(w.s.units[ally].shield, 80.);
        go(&mut w, 30);
        close(w.s.units[ally].shield, 160.);
        close(w.s.units[a].shield, 160.);
        close(w.s.units[b].shield, 0.);
        close(w.s.units[b].hp, 5000.);
    }

    #[test]
    fn e_flight_recast_detonates_at_destination_once_not_on_passage() {
        let (mut w, a, b) = duel(8, 950.);
        let midway = at_pos(&mut w, 1, 410., 0.);
        w.s.heroes[8].ap = 100.;
        aim(&mut w, 8, Slot::E, 950., 0.);
        go(&mut w, 10);
        let cost = w.s.heroes[8].mana;
        aim(&mut w, 8, Slot::E, 950., 0.);
        close(w.s.heroes[8].mana, cost);
        let log = hits(&mut w, a, b, 190);
        losses(&log, &[145.]);
        assert!(log[0].0 >= ms(250 + 750));
        close(w.s.units[midway].hp, 5000.);
    }

    #[test]
    fn r_detonates_then_reapplies_illumination() {
        let (mut w, a, b) = duel(8, 610.);
        w.s.heroes[8].ap = 100.;
        aim(&mut w, 8, Slot::Q, 950., 0.);
        go(&mut w, 35);
        aim(&mut w, 8, Slot::R, 1800., 0.);
        let log = hits(&mut w, a, b, 36);
        close(log.iter().map(|p| p.1).sum(), 420. + 165.);
        assert!(w.mark_index(a, b, MarkKind::Illumination).is_some());
        assert!(w.s.units[b].revealed_until[1] > w.tick());
    }
}

mod morgana {
    use super::*;
    #[test]
    fn p_siphon_heals_from_champion_not_melee_minion() {
        for hero in [true, false] {
            let (mut w, a, b) = duel(9, 620.);
            let victim = if hero {
                b
            } else {
                creep(&mut w, Team::Blue, 270., 0.)
            };
            w.s.units[victim].mr = 100.;
            w.s.units[a].hp = 2000.;
            aim(&mut w, 9, Slot::Q, 1000., 0.);
            for _ in 0..34 {
                let hp = w.s.units[a].hp;
                go(&mut w, 1);
                if let Some(e) = w.trace().iter().find(|e| e.target == victim) {
                    close(e.loss, 40.);
                    assert!(!crate::clock::due(w.tick() - 1, 500));
                    close(w.s.units[a].hp - hp, if hero { 7.2 } else { 0. });
                    break;
                }
            }
            assert!(w.s.units[victim].hp < w.s.units[victim].max_hp);
        }
    }

    #[test]
    fn q_every_rank_stops_at_first_and_roots_for_its_rank() {
        for rank in 1..=5 {
            let (mut w, a, b) = duel(9, 410.);
            let c = at_pos(&mut w, 1, 720., 0.);
            w.s.heroes[9].rank[0] = rank;
            w.s.heroes[9].ap = 100.;
            aim(&mut w, 9, Slot::Q, 1200., 0.);
            let log = hits(&mut w, a, b, 45);
            losses(&log, &[170. + 55. * f64::from(rank - 1)]);
            assert_eq!(
                w.s.units[b].root,
                log[0].0 + ms(2000 + 250 * u32::from(rank - 1))
            );
            assert_eq!(w.s.units[c].root, 0);
        }
    }

    #[test]
    fn w_rechecks_occupancy_and_missing_health_each_pulse() {
        let (mut w, a, b) = duel(9, 600.);
        w.s.heroes[9].ap = 100.;
        w.s.heroes[9].rank[1] = 5;
        aim(&mut w, 9, Slot::W, 600., 0.);
        go(&mut w, 8);
        losses(&hits(&mut w, a, b, 1), &[45.]);
        at_pos(&mut w, 0, 1200., 0.);
        assert!(hits(&mut w, a, b, 30).is_empty());
        at_pos(&mut w, 0, 600., 0.);
        w.s.units[b].hp = 2500.;
        losses(&hits(&mut w, a, b, 1), &[67.5]);
        let rest = hits(&mut w, a, b, 130);
        assert_eq!(
            rest.iter().map(|h| h.0).collect::<Vec<_>>(),
            [54, 69, 84, 99, 115, 130, 145]
        );
    }

    #[test]
    fn e_physical_damage_bypasses_shield_then_magic_consumes_it() {
        let (mut w, a, b) = duel(9, 370.);
        w.s.heroes[9].ap = 100.;
        targeted(&mut w, 9, Slot::E, a);
        close(w.s.units[a].magic_shield, 170.);
        let mut h = Impact::spell(b, a, 80., DamageType::Physical);
        h.stun = sec(1);
        w.settle(vec![h]).unwrap();
        close(w.s.units[a].hp, 4920.);
        close(w.s.units[a].magic_shield, 170.);
        assert_eq!(w.s.units[a].stunned, 0);
        w.settle(vec![Impact::spell(b, a, 200., DamageType::Magic)])
            .unwrap();
        close(w.s.units[a].magic_shield, 0.);
        close(w.s.units[a].hp, 4890.);
    }

    #[test]
    fn r_broken_link_cannot_reconnect_or_stun() {
        let (mut w, a, b) = duel(9, 350.);
        let other = at_pos(&mut w, 1, -300., 0.);
        aim(&mut w, 9, Slot::R, 0., 0.);
        let mut log = hits(&mut w, a, b, 20);
        at_pos(&mut w, 1, -1050., 0.);
        go(&mut w, 2);
        at_pos(&mut w, 1, -300., 0.);
        log.extend(hits(&mut w, a, b, 95));
        losses(&log, &[200., 200.]);
        assert_eq!(log[1].0 - log[0].0, sec(3));
        assert_eq!(w.s.units[b].stunned, log[1].0 + ms(1500));
        assert_eq!(w.s.units[other].stunned, 0);
    }
}

mod interactions {
    use super::*;

    #[test]
    fn ashe_q_flurry_five_carve_stacks_one_attack() {
        let (mut w, a, b) = duel(0, 360.);
        w.s.heroes[0].items[0] = 3071;
        w.refresh_stats(0);
        w.s.heroes[0].focus = 4;
        aim(&mut w, 0, Slot::Q, 0., 0.);
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 29);
        assert_eq!(log.len(), 5);
        close(w.s.units[b].carve_reduction, 0.30);
    }

    #[test]
    fn ahri_p_kill_credit_window_for_both_heal_and_additional_r_cast() {
        for (when, eligible) in [(ms(2800), true), (ms(3200), false)] {
            let (mut w, a, b) = duel(3, 1050.);
            let ally = w.actor(0);
            aim(&mut w, 3, Slot::R, -500., 0.);
            basic(&mut w, a, b);
            go(&mut w, when);
            w.s.units[a].hp = 3000.;
            let before = w.s.heroes[3].runtime.recasts;
            w.settle(vec![Impact::basic(ally, b, 9000.)]).unwrap();
            assert_eq!(w.s.units[a].hp > 3000., eligible);
            assert_eq!(w.s.heroes[3].runtime.recasts, before + u8::from(eligible));
        }
    }

    #[test]
    fn leona_w_flat_reduction_before_armor_caps_at_half() {
        let (mut w, a, b) = duel(4, 210.);
        aim(&mut w, 4, Slot::W, 0., 0.);
        w.s.units[a].armor = 100.;
        for (raw, expected) in [(10., 2.5), (100., 46.)] {
            let hp = w.s.units[a].hp;
            w.settle(vec![Impact::spell(b, a, raw, DamageType::Physical)])
                .unwrap();
            close(hp - w.s.units[a].hp, expected);
        }
    }

    #[test]
    fn ezreal_w_detonating_q_refunds_cost_plus_sixty_mana() {
        let (mut w, a, b) = duel(5, 290.);
        // W refreshes derived stats. Use the real mana pool for the refund test.
        w.refresh_stats(5);
        w.s.heroes[5].mana = w.s.heroes[5].max_mana / 2.;
        aim(&mut w, 5, Slot::W, 800., 0.);
        go(&mut w, 17);
        let before = w.s.heroes[5].mana;
        aim(&mut w, 5, Slot::Q, 800., 0.);
        let log = hits(&mut w, a, b, 13);
        assert_eq!(log.len(), 2);
        close(w.s.heroes[5].mana, before + 60.);
    }
}

mod definitions_test;
mod migration;
mod regressions;
