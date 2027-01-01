use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Trail {
    pub goal: Point,
    pub next: usize,
    pub points: Vec<Point>,
    pub retry: u32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Ticket {
    pub seat: u8,
    pub tick: u32,
    pub seq: u64,
    pub kind: CommandKind,
    pub epoch: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Windup {
    pub target: EntityId,
    pub finish: u32,
    pub garen_q_rank: Option<u8>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct CastState {
    pub target_life: Option<u32>,
    pub precast_stacks: u8,
    pub slot: Slot,
    pub target: Option<EntityId>,
    pub point: Point,
    pub finish: u32,
    pub cast: u64,
    pub rank: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Unit {
    pub serial: u64,
    pub path: Trail,
    pub site: Option<u8>,
    pub monster: Option<MonsterKind>,
    pub pet: Option<PetKind>,
    pub owner: Option<EntityId>,
    pub stealth_at: Option<u32>,
    pub empowered: bool,
    pub lane: Option<u8>,
    pub kind: Kind,
    pub seat: Option<u8>,
    pub team: Team,
    pub pos: Point,
    pub previous: Point,
    pub radius: f64,
    pub path_radius: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub armor: f64,
    pub mr: f64,
    pub ad: f64,
    pub ms: f64,
    pub range: f64,
    pub attack_speed: f64,
    pub bonus_attack_speed: f64,
    pub cripple: f64,
    pub stolen_speed: f64,
    pub directional_speed: f64,
    pub missile: f64,
    pub windup: f64,
    pub order: Order,
    pub swing: Option<Windup>,
    pub attacks_at: u32,
    pub stunned: u32,
    pub silence: u32,
    pub immune_until: u32,
    pub block_until: u32,
    pub reflect: f64,
    pub root: u32,
    pub ghost: u32,
    pub grace: Option<(EntityId, u32)>,
    pub pushed: Option<(Point, u32)>,
    pub fear: Option<(Point, u32)>,
    pub elder_lock: u32,
    pub tenacity_until: u32,
    pub tenacity: f64,
    pub haste_until: u32,
    pub haste: f64,
    pub shred_until: u32,
    pub shred: f64,
    pub reduced_until: u32,
    pub reduction: f64,
    pub slow_curve: SlowCurve,
    pub tracked: bool,
    pub revealed_until: [u32; 2],
    pub slow_until: u32,
    pub slow_immune: u32,
    pub slow: f64,
    pub shield: f64,
    pub stone: f64,
    pub overheal: f64,
    pub wounds: u32,
    pub healing_reduction: f64,
    pub passive_speed: f64,
    pub travel_speed: f64,
    pub slow_resist: f64,
    pub carve_reduction: f64,
    pub carve_until: u32,
    pub flat_speed: f64,
    pub flat_until: u32,
    pub item_tenacity: f64,
    pub pass_through: bool,
    pub regen_at_ms: u32,
    pub magic_shield: f64,
    pub magic_only: f64,
    pub magic_only_until: u32,
    pub magic_until: u32,
    pub untargetable: u32,
    pub charm: Option<(EntityId, u32)>,
    pub shield_until: u32,
    pub sight: f64,
    pub life: u32,
}
impl Unit {
    pub(crate) fn locked_strike(&self, heroes: &[Hero], rules: &Rules, t: u32) -> bool {
        self.swing.is_some()
            && self
                .seat
                .and_then(|s| heroes[usize::from(s)].armed_strike(rules, t))
                .is_some_and(|p| p.uncancellable)
    }
    pub fn interrupt_basic(&mut self) {
        if self.swing.is_some_and(|s| s.garen_q_rank.is_none()) {
            self.swing = None;
        }
    }

    pub fn blank(kind: Kind, team: Team, pos: Point, serial: u64) -> Self {
        Self {
            serial,
            path: Trail::default(),
            site: None,
            monster: None,
            pet: None,
            owner: None,
            stealth_at: None,
            empowered: false,
            lane: None,
            kind,
            seat: None,
            team,
            pos,
            previous: pos,
            radius: 0.,
            path_radius: 0.,
            hp: 1.,
            max_hp: 1.,
            armor: 0.,
            mr: 0.,
            ad: 0.,
            ms: 0.,
            range: 0.,
            attack_speed: 0.,
            bonus_attack_speed: 0.,
            cripple: 0.,
            stolen_speed: 0.,
            directional_speed: 0.,
            missile: 0.,
            windup: 0.,
            order: Order::Idle,
            swing: None,
            attacks_at: 0,
            stunned: 0,
            silence: 0,
            immune_until: 0,
            block_until: 0,
            reflect: 0.,
            root: 0,
            ghost: 0,
            grace: None,
            pushed: None,
            fear: None,
            elder_lock: 0,
            tenacity_until: 0,
            tenacity: 0.,
            haste_until: 0,
            haste: 0.,
            shred_until: 0,
            shred: 0.,
            reduced_until: 0,
            reduction: 0.,
            slow_curve: SlowCurve::Constant,
            tracked: false,
            revealed_until: [0; 2],
            slow_until: 0,
            slow_immune: 0,
            slow: 0.,
            shield: 0.,
            stone: 0.,
            overheal: 0.,
            wounds: 0,
            healing_reduction: 0.,
            passive_speed: 0.,
            travel_speed: 0.,
            slow_resist: 0.,
            carve_reduction: 0.,
            carve_until: 0,
            flat_speed: 0.,
            flat_until: 0,
            item_tenacity: 0.,
            pass_through: false,
            regen_at_ms: 0,
            magic_shield: 0.,
            magic_only: 0.,
            magic_only_until: 0,
            magic_until: 0,
            untargetable: 0,
            charm: None,
            shield_until: 0,
            sight: 0.,
            life: 1,
        }
    }
    pub fn alive(&self) -> bool {
        self.hp > 0.
    }
    pub fn raw_speed(&self, t: u32) -> f64 {
        let haste = if self.haste_until > t {
            1. + self.haste
        } else {
            1.
        };
        let slow = if self.slow_until > t && self.slow_immune <= t {
            self.slow_curve.strength(self.slow, t, self.slow_until)
        } else {
            0.
        };
        (self.ms
            + self.stolen_speed
            + if self.flat_until > t {
                self.flat_speed
            } else {
                0.
            })
            * (haste + self.passive_speed + self.travel_speed + self.directional_speed)
            * (1. - slow * (1. - self.slow_resist))
    }
    pub fn moving_speed(&self, t: u32) -> f64 {
        let raw = self.raw_speed(t);
        if raw > 490. {
            raw * 0.5 + 230.
        } else if raw > 415. {
            raw * 0.8 + 83.
        } else if raw < 220. {
            raw * 0.5 + 110.
        } else {
            raw
        }
    }
    pub fn healing(&self, t: u32) -> f64 {
        if self.wounds > t {
            1. - self.healing_reduction
        } else {
            1.
        }
    }
    pub fn control(&self, t: u32, ticks: u32) -> u32 {
        if self.tenacity_until > t || self.item_tenacity > 0. {
            let mult = if self.tenacity_until > t {
                1. - self.tenacity
            } else {
                1.
            };
            ((ticks as f64 * mult * (1. - self.item_tenacity)).ceil() as u32)
                .max(ms(300).min(ticks))
        } else {
            ticks
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Spin {
    pub cooldown: u32,
    pub start: u32,
    pub count: u32,
    pub done: u32,
    pub rank: u8,
    pub hits: Vec<(EntityId, u8)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Hero {
    pub runtime: crate::spell_effects::Runtime,
    pub travel: crate::travel::Travel,
    pub id: EntityId,
    pub champion: Champion,
    pub home: Point,
    pub mana: f64,
    pub max_mana: f64,
    pub level: u8,
    pub xp: f64,
    pub gold: f64,
    pub items: [u16; 6],
    pub rank: [u8; 4],
    pub ready: [u32; 4],
    pub skill_points: u8,
    pub recall_until: u32,
    pub respawn_tick: u32,
    pub cast: Option<CastState>,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub contributors: [Option<u32>; SEATS],
    pub last_player: Option<u8>,
    pub cs: u32,
    pub gear: crate::equipment::Gear,
    pub bonus_ad: f64,
    pub ap: f64,
    pub bonus_hp: f64,
    pub on_hit: f64,
    pub lifesteal: f64,
    pub omnivamp: f64,
    pub item_as: f64,
    pub mana_regen: f64,
    pub focus: u8,
    pub focus_decay_ms: u32,
    pub q_until: u32,
    pub e_charges: u8,
    pub e_next_ms: u32,
    pub passive_until: u32,
    pub permanent_stacks: u32,
    pub stock: [SpellStock; 4],
    pub courage: u16,
    pub spin: Option<Spin>,
    pub buffs: crate::trinkets::Buffs,
}
impl Hero {
    pub(crate) fn armed_strike<'a>(
        &self,
        rules: &'a Rules,
        t: u32,
    ) -> Option<&'a composition::Strike> {
        let (inv, until) = self.runtime.empowered.as_ref()?;
        if t >= *until {
            return None;
        }
        inv.read(rules).strike()
    }
    pub fn spawn(
        pool: &mut Pool<Unit>,
        rules: &Rules,
        seat: u8,
        champion: Champion,
        pos: Point,
    ) -> Self {
        let kit = &rules.champions[champion as usize];
        let mut u = Unit::blank(Kind::Hero, Team::of(seat), pos, seat as u64 + 1);
        u.seat = Some(seat);
        u.radius = kit.radius;
        u.path_radius = kit.path_radius;
        u.hp = kit.hp;
        u.max_hp = kit.hp;
        u.ms = kit.ms;
        u.ad = kit.ad;
        u.range = kit.range;
        u.armor = kit.armor;
        u.mr = kit.mr;
        u.attack_speed = kit.base_as;
        u.missile = kit.missile.expect("validated playable basic attack");
        u.windup = kit.windup / kit.base_as;
        u.sight = rules.general.champ_sight;
        u.pass_through = rules
            .try_passive(champion)
            .is_some_and(SpellDefinition::permanent_ghost);
        let id = pool.insert(u);
        Self {
            id,
            champion,
            runtime: Default::default(),
            travel: Default::default(),
            home: pos,
            mana: kit.mana,
            max_mana: kit.mana,
            level: 1,
            xp: 0.,
            gold: rules.general.gold,
            items: [0; 6],
            rank: [0; 4],
            ready: [0; 4],
            skill_points: 1,
            recall_until: 0,
            respawn_tick: 0,
            cast: None,
            kills: 0,
            deaths: 0,
            assists: 0,
            contributors: [None; SEATS],
            last_player: None,
            cs: 0,
            gear: Default::default(),
            bonus_ad: 0.,
            ap: 0.,
            bonus_hp: 0.,
            on_hit: 0.,
            lifesteal: rules
                .try_passive(champion)
                .and_then(|p| p.passive_lifesteal(1))
                .unwrap_or(0.),
            omnivamp: 0.,
            item_as: 0.,
            mana_regen: 0.,
            focus: 0,
            focus_decay_ms: 0,
            q_until: 0,
            e_charges: 0,
            e_next_ms: 0,
            passive_until: 0,
            permanent_stacks: 0,
            stock: Default::default(),
            courage: 0,
            spin: None,
            buffs: crate::trinkets::Buffs::new(rules),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct EventStream {
    pub next: u64,
    pub log: VecDeque<Event>,
}
impl Default for EventStream {
    fn default() -> Self {
        Self {
            next: 1,
            log: VecDeque::new(),
        }
    }
}
impl EventStream {
    pub fn push(&mut self, mut event: Event) {
        event.id = self.next;
        self.next += 1;
        if self.log.len() >= 1024 {
            self.log.pop_front();
        }
        self.log.push_back(event)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Payload {
    Spell(EntityId),
    Basic {
        critical: bool,
        target: EntityId,
        life: u32,
    },
    Flurry {
        target: EntityId,
        life: u32,
        first: bool,
        critical: bool,
    },
    Hawk {
        trail: f64,
    },
    Crystal {
        traveled: f64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Shot {
    pub owner: EntityId,
    pub team: Team,
    pub pos: Point,
    pub dir: Point,
    pub speed: f64,
    pub radius: f64,
    pub damage: f64,
    pub left: f64,
    pub kind: Payload,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum ZoneKind {
    Sight,
    Reveal(Team),
    Field(Detection, Occlusion),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Zone {
    pub area_cast: Option<u64>,
    pub center: Point,
    pub until: u32,
    pub radius: f64,
    pub owner: EntityId,
    pub kind: ZoneKind,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SharedBarrier {
    pub id: u64,
    pub capacity: f64,
    pub expires: u32,
    pub holders: Vec<EntityId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct State {
    pub cfg: Config,
    pub battle: Option<crate::lanes::Battle>,
    pub magic: crate::spellbook::Magic,
    pub tick: u32,
    pub rng: u64,
    pub serial: u64,
    pub cast_id: u64,
    pub heroes: [Hero; SEATS],
    pub units: Pool<Unit>,
    pub pending: VecDeque<Ticket>,
    pub epoch: [u32; SEATS],
    pub last_seq: [Option<u64>; SEATS],
    pub events: [EventStream; 2],
    pub knowledge: crate::public::Knowledge,
    pub last_seen: [[Option<LastSeen>; SEATS]; 2],
    // One opposing team per hero. Equipment knowledge survives death, unlike position.
    pub enemy_inventory: [Option<[u16; 6]>; SEATS],
    pub shots: crate::projectiles::Projectiles,
    pub scheduled: Vec<scheduled::ScheduledAction>,
    // Hit event IDs are monotonic. One closed-tick watermark rejects stale
    // producers without retaining an ever-growing set of completed actions.
    pub closed_event: u64,
    pub zones: Vec<Zone>,
    pub barriers: Vec<SharedBarrier>,
    pub cast_hits: crate::hit_history::CastHits,
    pub effects: effects::EffectSystem,
    pub event_serial: u64,
    pub first_blood: bool,
    pub winner: Option<Team>,
    pub paused: bool,
    pub sight_sources: crate::sight::Sources,
}
impl State {
    pub fn fixture(cfg: Config, rules: &Rules) -> Self {
        let mut units = Pool::new(256);
        let heroes = std::array::from_fn(|i| {
            let pos = Point::new(
                if i < 5 { -2350. } else { 2350. },
                ((i % 5) as f64 - 2.) * 220.,
            );
            Hero::spawn(&mut units, rules, i as u8, cfg.roster[i], pos)
        });
        Self {
            cfg,
            battle: None,
            magic: Default::default(),
            tick: 0,
            rng: cfg.seed,
            serial: SEATS as u64,
            cast_id: 0,
            heroes,
            units,
            pending: VecDeque::new(),
            epoch: [1; SEATS],
            last_seq: [None; SEATS],
            events: Default::default(),
            knowledge: Default::default(),
            last_seen: Default::default(),
            enemy_inventory: Default::default(),
            shots: Default::default(),
            scheduled: vec![],
            closed_event: 0,
            zones: vec![],
            barriers: vec![],
            cast_hits: Default::default(),
            effects: Default::default(),
            event_serial: 0,
            first_blood: false,
            winner: None,
            paused: false,
            sight_sources: Default::default(),
        }
    }
}

/// Recharge advances in absolute milliseconds, independent of the short
/// cast-to-cast lockout. Materialize available charges only when spending.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SpellStock {
    spent: u8,
    next_ms: u32,
}
impl SpellStock {
    pub fn consume(&mut self, tick: u32, max: u8, interval_ms: u32, lockout: u32) -> u32 {
        let now = elapsed_ms(tick);
        while self.spent > 0 && self.next_ms <= now {
            self.spent -= 1;
            self.next_ms = self.next_ms.saturating_add(interval_ms);
        }
        if self.spent == 0 {
            self.next_ms = now.saturating_add(interval_ms);
        }
        debug_assert!(self.spent < max);
        self.spent = self.spent.saturating_add(1);
        let ready = cooldown::start(tick, lockout);
        if self.spent == max {
            ready.max(ms(self.next_ms))
        } else {
            ready
        }
    }
    pub fn available(self, tick: u32, max: u8) -> bool {
        self.spent < max || self.next_ms <= elapsed_ms(tick)
    }
}
