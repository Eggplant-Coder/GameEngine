//! Explicit rendering/physics fixtures. Never used to count normal wins.
//! Scripted requests use the same command validator and real ability pipeline.
use crate::{state::Ticket, *};
pub const DUMMY_HEALTH: f64 = 1_000_000.;
pub const DUMMY_MANA: f64 = 100_000.;
impl World {
    pub(crate) fn prepare_load_case(&mut self) {
        let barrage = self.s.cfg.map == MapKind::Barrage;
        for i in 0..SEATS {
            let hero = &mut self.s.heroes[i];
            hero.level = 18;
            hero.rank = [5, 5, 5, 3];
            hero.skill_points = 0;
            hero.e_charges = 2;
            self.refresh_stats(i);
            let h = &mut self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            let s = if i < 5 { -1. } else { 1. };
            let k = (i % 5) as f64 - 2.;
            // Place both teams on the walkable middle-lane diagonal.
            let offset = if barrage { 360. } else { 310. };
            u.pos = rift().reachable(
                Point::new(s * offset + 115. * k, -s * offset + 115. * k),
                u.path_radius,
                u.team,
            );
            u.previous = u.pos;
            u.hp = u.max_hp;
            h.mana = h.max_mana;
        }
        self.rebuild_index();
        self.record_sight()
    }
    pub(crate) fn load_case_orders(&mut self) {
        let t = self.s.tick;
        let phase = elapsed_ms(t) % 4000;
        if self.s.cfg.map == MapKind::Barrage {
            if phase < TICK_MS || due_from(t, 417, 4000) {
                for seat in 0..10 {
                    let d = if seat < 5 { 1. } else { -1. };
                    let p = Point::new(1600. * d, -1600. * d);
                    let order = if phase < TICK_MS {
                        CommandKind::Cast {
                            slot: Slot::W,
                            point: p,
                            target: None,
                        }
                    } else {
                        CommandKind::AttackMove(Point::new(0., 0.))
                    };
                    self.script_order(seat, order)
                }
            }
            return;
        }
        // Fixed inputs from both directions, never a strategy or observation loop.
        let phase = elapsed_ms(t) % 2000;
        let Some(event) = [0, 450, 1000, 1500]
            .into_iter()
            .find(|&when| phase >= when && phase - when < TICK_MS)
        else {
            return;
        };
        for seat in 0..10u8 {
            let opposite = (seat + 5) % 10;
            let foe = self.actor(opposite);
            let dir = if seat < 5 { 1. } else { -1. };
            let other = self.actor(if seat < 5 { 7 } else { 2 });
            let order = match event {
                0 => {
                    let slot = match seat {
                        0 => Slot::W,
                        1 => Slot::E,
                        2 => Slot::E,
                        3 => Slot::Q,
                        4 => Slot::W,
                        5 => Slot::Q,
                        6 => Slot::Q,
                        7 => Slot::Q,
                        8 => Slot::Q,
                        _ => Slot::W,
                    };
                    CommandKind::Cast {
                        slot,
                        point: Point::new(375. * dir, -375. * dir),
                        target: None,
                    }
                }
                450 if seat == 7 => CommandKind::Cast {
                    slot: Slot::Q,
                    point: Point::new(-470., 470.),
                    target: None,
                },
                450 => CommandKind::Attack(foe),
                1000 => {
                    let index = (elapsed_ms(t) / 2000) % 3;
                    let slot = [Slot::R, Slot::E, Slot::W][index as usize];
                    let a = self
                        .rules
                        .spell(self.s.cfg.roster[seat as usize], slot)
                        .unwrap();
                    let target = match a.target {
                        Aim::Enemy => Some(other),
                        Aim::Ally => Some(self.actor(seat)),
                        _ => None,
                    };
                    CommandKind::Cast {
                        slot,
                        point: Point::new(160. * dir, -160. * dir),
                        target,
                    }
                }
                _ => CommandKind::AttackMove(Point::ZERO),
            };
            self.script_order(seat, order)
        }
    }
    fn script_order(&mut self, seat: u8, kind: CommandKind) {
        let _ = self.apply(Ticket {
            seat,
            tick: self.s.tick,
            kind,
            epoch: self.s.epoch[seat as usize],
            seq: 0,
        });
    }
}
