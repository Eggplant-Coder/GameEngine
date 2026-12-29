use crate::{state::*, *};
use bincode::Options;
use sha2::{Digest, Sha256};
use std::sync::Arc;
pub const MAX_FUTURE: u32 = 3600;
const SNAP_LIMIT: u64 = 32 * 1024 * 1024;
const MAGIC: &[u8] = version::SNAPSHOT;
const HEADER: usize = 4 + 4 + 32 + 32;

#[derive(Clone)]
pub struct World {
    pub(crate) replay_log: Option<Box<replay_digest::Timeline>>,
    pub(crate) rules: Arc<Rules>,
    pub(crate) s: State,
    pub(crate) key: Route,
    pub(crate) grid: Grid,
    pub(crate) vision: Grid,
    pub(crate) candidates: Vec<EntityId>,
    // Tick-local orders. Every wave observes the same pre-move attack graph.
    pub(crate) lane_orders: Vec<crate::lanes::MarchPlan>,
    pub(crate) trace: Vec<resolution::Applied>,
    // Same-tick workspace. Timed jobs live on their owning simulation object.
    pub(crate) dispatch: dispatch::Queue,
    pub(crate) ends: Vec<intercept::Termination>,
    pub(crate) usage: Usage,
}
impl World {
    pub fn new(key: Route, mut cfg: Config) -> Result<Self, Reject> {
        if key.generation == 0 || cfg.limit == 0 || cfg.limit > MAX_WORLD_TICKS {
            return Err(Reject::InvalidConfig);
        }
        let rules = shared_rules();
        match cfg.map {
            MapKind::Barrage => cfg.roster = [Champion::Ashe; SEATS],
            MapKind::Teamfight => cfg.roster = DEFAULT_ROSTER,
            _ => {}
        }
        let s = match cfg.map {
            MapKind::Fixture => State::fixture(cfg, &rules),
            MapKind::Rift | MapKind::Teamfight | MapKind::Barrage => State::rift(cfg, &rules),
        };
        let mut world = Self::from_state(key, s, rules);
        if matches!(cfg.map, MapKind::Teamfight | MapKind::Barrage) {
            world.prepare_load_case()
        }
        Ok(world)
    }
    pub(crate) fn from_state(key: Route, s: State, rules: Arc<Rules>) -> Self {
        let mut world = Self {
            replay_log: None,
            key,
            s,
            rules,
            grid: Grid::default(),
            vision: Grid::new(1024),
            candidates: Vec::new(),
            lane_orders: Vec::new(),
            trace: vec![],
            ends: vec![],
            dispatch: Default::default(),
            usage: Default::default(),
        };
        world.rebuild_index();
        world.account();
        world
    }
    pub fn shares_catalog(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rules, &other.rules)
    }
    pub(crate) fn rebuild_index(&mut self) {
        self.grid.clear();
        self.vision.clear();
        for (id, u) in self.s.units.iter() {
            if !u.alive() {
                continue;
            }
            self.grid
                .insert(id, Bounds::sweep(u.previous, u.pos, u.radius));
            if u.sight > 0. && u.team != Team::Neutral {
                self.vision.insert(id, Bounds::disc(u.pos, u.sight))
            }
        }
    }
    pub fn trace(&self) -> &[resolution::Applied] {
        &self.trace
    }
    pub fn last_sequence(&self, seat: u8) -> Result<u64, Reject> {
        self.s
            .last_seq
            .get(seat as usize)
            .copied()
            .map(|v| v.unwrap_or(0))
            .ok_or(Reject::BadSeat)
    }
    pub fn route(&self) -> Route {
        self.key
    }
    pub fn config(&self) -> Config {
        self.s.cfg
    }
    pub fn tick(&self) -> u32 {
        self.s.tick
    }
    pub fn paused(&self) -> bool {
        self.s.paused
    }
    pub fn pause(&mut self, pause: bool) {
        self.s.paused = pause
    }
    pub fn winner(&self) -> Option<Team> {
        self.s.winner
    }
    pub fn truncated(&self) -> bool {
        self.s.winner.is_none() && self.s.tick >= self.s.cfg.limit
    }
    pub fn done(&self) -> bool {
        self.s.winner.is_some() || self.truncated()
    }
    pub fn reset(&mut self, cfg: Config) -> Result<(), Reject> {
        *self = Self::new(
            Route::new(
                self.key.match_id,
                self.key.generation.checked_add(1).ok_or(Reject::Capacity)?,
            ),
            cfg,
        )?;
        Ok(())
    }
    pub fn seat(&self, seat: u8) -> Result<Permit, Reject> {
        let epoch = *self.s.epoch.get(seat as usize).ok_or(Reject::BadSeat)?;
        Ok(Permit {
            seat,
            route: self.key,
            epoch,
        })
    }
    /// Only a trusted host grants permits. Transferring a seat revokes its queued commands.
    pub fn transfer(&mut self, seat: u8) -> Result<Permit, Reject> {
        let i = seat as usize;
        let p = self.seat(seat)?;
        self.s.epoch[i] = p.epoch.checked_add(1).ok_or(Reject::Capacity)?;
        self.s.last_seq[i] = None;
        self.s.pending.retain(|c| c.seat != seat);
        self.seat(seat)
    }
    pub fn submit(&mut self, p: Permit, c: Command) -> Result<Receipt, Reject> {
        if c.route != self.key || p.route != self.key {
            return Err(Reject::StaleWorld);
        }
        if p != self.seat(c.seat)? {
            return Err(Reject::WrongSeat);
        }
        if self.done() {
            return Err(Reject::Terminal);
        }
        if c.tick < self.s.tick {
            return Err(Reject::Past);
        }
        if c.tick - self.s.tick > MAX_FUTURE || c.tick >= self.s.cfg.limit {
            return Err(Reject::TooFarAhead);
        }
        if self.s.last_seq[c.seat as usize].is_some_and(|v| c.seq <= v) {
            return Err(Reject::Duplicate);
        }
        if self.s.pending.len() >= 4096 {
            return Err(Reject::Capacity);
        }
        if c.kind.point().is_some_and(|q| !q.valid()) {
            return Err(Reject::InvalidPoint);
        }
        if let Some(id) = c.kind.target() {
            self.validate_target(c.seat, id, matches!(c.kind, CommandKind::Attack(_)))?;
        }
        self.s.last_seq[c.seat as usize] = Some(c.seq);
        let key = (c.tick, c.seat, c.seq);
        let i = self
            .s
            .pending
            .partition_point(|x| (x.tick, x.seat, x.seq) < key);
        self.s.pending.insert(
            i,
            Ticket {
                seat: c.seat,
                seq: c.seq,
                tick: c.tick,
                kind: c.kind,
                epoch: p.epoch,
            },
        );
        // A same-tick command leaves the queue before the end-of-tick sample.
        if let Some(log) = &mut self.replay_log {
            log.accept(self.s.tick, c);
        }
        self.usage
            .pending(self.s.pending.len(), self.s.pending.capacity());
        Ok(Receipt {
            seq: c.seq,
            scheduled_tick: c.tick,
        })
    }
    pub(crate) fn validate_target(
        &self,
        seat: u8,
        id: EntityId,
        enemy: bool,
    ) -> Result<(), Reject> {
        let team = Team::of(seat);
        if self.s.units.get(id).is_some_and(|u| {
            u.alive()
                && resolution::Capabilities::of(u.kind).target()
                && self.exposed(u)
                && u.untargetable <= self.s.tick
                && (!enemy || u.team != team)
                && self.visible(team, u)
        }) {
            Ok(())
        } else {
            Err(Reject::InvalidTarget)
        }
    }
    pub(crate) fn visible(&self, team: Team, u: &Unit) -> bool {
        if u.team == team {
            return true;
        }
        if !u.alive() || u.untargetable > self.s.tick {
            return false;
        }
        if u.kind == Kind::Super && self.s.battle.is_some() {
            return true;
        }
        if team != Team::Neutral
            && (u.revealed_until[team.side()] > self.s.tick || self.dash_reveals(team, u))
        {
            return true;
        }
        if u.stealth_at.is_some_and(|t| t <= self.s.tick) {
            return self.control_vision(team, u.pos)
                || self.vision.any(Bounds::disc(u.pos, 0.), |i| {
                    self.s.units.get(i).is_some_and(|v| {
                        v.alive()
                            && v.team == team
                            && v.kind == Kind::Turret
                            && u.pos.distance(v.pos) <= 1100.
                            && rift().sight(v.pos, u.pos)
                    })
                });
        }
        if let Some(b) = &self.s.battle
            && b.jungle.shrines.iter().any(|&(owner, p, ends)| {
                owner == team
                    && ends > self.s.tick
                    && (u.pos - p).len2() <= self.rules.jungle.assumptions.shrine_sight.powi(2)
                    && rift().sight(p, u.pos)
            })
        {
            return true;
        }
        if self.s.zones.iter().any(|z| {
            z.until > self.tick()
                && match z.kind {
                    ZoneKind::Sight => self.s.units.get(z.owner).is_some_and(|a| a.team == team),
                    ZoneKind::Reveal(who) => who == team,
                }
                && (z.center - u.pos).len2() <= z.radius * z.radius
        }) {
            return true;
        }
        self.vision.any(Bounds::disc(u.pos, 0.), |id| {
            let Some(v) = self.s.units.get(id) else {
                return false;
            };
            v.team == team
                && v.alive()
                && v.sight > 0.
                && !(v.kind == Kind::Ward
                    && v.stealth_at.is_some()
                    && self.control_vision(team.opp(), v.pos))
                && (v.pos - u.pos).len2() <= v.sight * v.sight
                && (self.s.battle.is_none() || {
                    let a = if v.kind.structure() {
                        v.pos.towards(u.pos, v.radius)
                    } else {
                        v.pos
                    };
                    let b = if u.kind.structure() {
                        u.pos.towards(v.pos, u.radius)
                    } else {
                        u.pos
                    };
                    rift().sight(a, b)
                })
        })
    }
    pub(crate) fn actor(&self, seat: u8) -> EntityId {
        self.s.heroes[seat as usize].id
    }
    pub(crate) fn emit(
        &mut self,
        kind: EventKind,
        src: EntityId,
        target: Option<EntityId>,
        value: f64,
    ) {
        for team in [Team::Blue, Team::Red] {
            let shown = |id| self.s.units.get(id).is_some_and(|u| self.visible(team, u));
            let source = shown(src).then_some(src);
            let t = target.filter(|&v| shown(v));
            if target.is_some() && t.is_none() || source.is_none() && t.is_none() {
                continue;
            }
            if matches!(
                kind,
                EventKind::Purchase
                    | EventKind::Sale
                    | EventKind::Learned(_)
                    | EventKind::Gold
                    | EventKind::LastHit
            ) && self.s.units.get(src).is_none_or(|u| u.team != team)
            {
                continue;
            }
            if self.s.battle.is_some()
                && kind == EventKind::Death
                && let Some(i) = t.and_then(|id| self.s.units[id].seat)
            {
                self.s.last_seen[team.side()][i as usize] = None;
            }
            self.s.events[team.side()].push(Event {
                id: 0,
                tick: self.s.tick,
                seq: None,
                kind,
                source,
                target: t,
                value,
            });
        }
    }
    pub fn observe(&self, seat: u8) -> Result<Frame, Reject> {
        self.observe_since(seat, 0)
    }
    pub fn team_frame(
        &self,
        team: Team,
        mask: u32,
        after: u64,
    ) -> Result<Option<TeamFrame>, Reject> {
        if team == Team::Neutral || mask >= 1 << SEATS {
            return Err(Reject::BadSeat);
        }
        let selected = mask & (31 << (team.side() * 5));
        if selected == 0 {
            return Ok(None);
        }
        let first = selected.trailing_zeros() as u8;
        let shared = self.observe_since(first, after)?;
        let mut range = vec![0u32; shared.units.len()];
        let mut actors = [None; SEATS];
        for (i, entry) in actors.iter_mut().enumerate() {
            if selected & (1 << i) == 0 {
                continue;
            }
            let actor = if i as u8 == first {
                shared.me
            } else {
                self.hero_view(i as u8)?
            };
            let reach = self.s.units[actor.id].radius + actor.range;
            for (flags, v) in range.iter_mut().zip(&shared.units) {
                if v.attackable && (actor.pos - v.pos).len2() <= (reach + v.radius).powi(2) {
                    *flags |= 1 << i
                }
            }
            *entry = Some(actor)
        }
        Ok(Some(TeamFrame {
            shared,
            actors,
            range,
        }))
    }
    fn hero_view(&self, seat: u8) -> Result<HeroView, Reject> {
        let hero = self.s.heroes.get(seat as usize).ok_or(Reject::BadSeat)?;
        let u = &self.s.units[hero.id];
        let order = match u.order {
            Order::Attack(id) if self.validate_target(seat, id, true).is_err() => Order::Idle,
            other => other,
        };
        let runtime = &hero.runtime;
        let me = HeroView {
            recasts: if runtime.recast_until > self.s.tick {
                runtime.recasts
            } else {
                0
            },
            recast_until: runtime.recast_until,
            recast_ready: runtime.recast_ready,
            charge_start: runtime
                .phase
                .filter(|p| p.inv.read(&self.rules).charge.is_some())
                .map(|p| p.start),
            stance: hero.q_until.max(runtime.ultimate).max(runtime.guard),
            stacks: runtime.stacks,
            ward_next: ms(hero.buffs.ward_next_ms),
            smite_next: ms(hero.buffs.smite_next_ms),
            e_next: ms(hero.e_next_ms),
            crit: hero.gear.crit,
            bonus_ad: hero.bonus_ad,
            id: hero.id,
            pos: u.pos,
            hp: u.hp,
            mana: hero.mana,
            max_mana: hero.max_mana,
            gold: hero.gold,
            rank: hero.rank,
            ready: hero.ready,
            items: hero.items,
            last_seq: self.s.last_seq[seat as usize].unwrap_or(0),
            item_ready: hero.items.map(|id| hero.gear.active_until(id)),
            treats: hero.gear.treats,
            actions: self.actions(seat as usize),
            flash_ready: hero.buffs.flash_ready,
            heal_ready: hero.buffs.heal_ready,
            smite_ready: hero.buffs.smite_ready,
            ward_ready: if hero.buffs.eye != 0 {
                hero.buffs.eye_lock
            } else {
                hero.buffs.ward_ready
            },
            eye: hero.buffs.eye,
            wards: hero.buffs.wards,
            smites: hero.buffs.smites,
            focus: hero.focus,
            e_charges: hero.e_charges,
            casting: hero.cast.map(|c| c.slot),
            release: hero.cast.map_or(0, |c| c.finish),
            respawn: hero.respawn_tick,
            kills: hero.kills,
            deaths: hero.deaths,
            assists: hero.assists,
            cs: hero.cs,
            ap: hero.ap,
            mr: u.mr,
            max_hp: u.max_hp,
            level: hero.level,
            next_level_xp: if hero.level >= 18 {
                0.
            } else {
                self.rules.general.xp_start + (hero.level - 1) as f64 * self.rules.general.xp_step
            },
            order,
            recall_until: hero.recall_until,
            attacks_at: u.attacks_at,
            skill_points: hero.skill_points,
            xp: hero.xp,
            ad: u.ad,
            armor: u.armor,
            ms: u.moving_speed(self.tick()),
            attack_speed: u.attack_speed,
            range: u.range + self.empower_range(Some(seat)),
        };
        Ok(me)
    }
    pub fn observe_since(&self, seat: u8, after: u64) -> Result<Frame, Reject> {
        let me = self.hero_view(seat)?;
        let team = Team::of(seat);
        let u = &self.s.units[me.id];
        // Start with the opposing roster's last observed equipment. The visible
        // rows below supply live data for allies and currently revealed enemies.
        let mut tab = [TabInventory::default(); SEATS];
        for (i, row) in tab.iter_mut().enumerate() {
            if Team::of(i as u8) != team
                && let Some(items) = self.s.enemy_inventory[i]
            {
                *row = TabInventory {
                    champion: Some(self.s.heroes[i].champion),
                    items,
                };
            }
        }
        let mut units = Vec::with_capacity(self.s.units.len());
        for (id, v) in self.s.units.iter() {
            if !self.visible(team, v) {
                continue;
            }
            let h = v.seat.map(|s| {
                let hero = &self.s.heroes[s as usize];
                tab[s as usize] = TabInventory {
                    champion: Some(hero.champion),
                    items: hero.items,
                };
                hero
            });
            let vulnerable =
                v.alive() && self.exposed(v) && resolution::Capabilities::of(v.kind).target();
            let attackable = v.team != team && vulnerable;
            let marked = self
                .s
                .effects
                .marks_on(id)
                .iter()
                .filter(|m| {
                    m.target == id
                        && m.until > self.tick()
                        && self.s.units.get(m.owner).is_some_and(|v| v.team == team)
                })
                .map(|m| m.stacks)
                .max()
                .unwrap_or(0);
            units.push(UnitView {
                score: h.map(|h| ScoreView {
                    kills: h.kills,
                    deaths: h.deaths,
                    assists: h.assists,
                    cs: h.cs,
                    items: h.items,
                }),
                ad: v.ad,
                armor: v.armor,
                mr: v.mr,
                range: v.range,
                attack_speed: v.attack_speed,
                ms: if v.ms > 0. {
                    v.moving_speed(self.s.tick)
                } else {
                    0.
                },
                casting: h.and_then(|h| h.cast.map(|c| c.slot)),
                cast_pose: h.and_then(|h| self.cast_pose(team, v, h)),
                attack_buff: h
                    .and_then(|h| h.runtime.empowered)
                    .filter(|(_, until)| *until > self.tick())
                    .map(|(inv, _)| inv.key.slot),
                release: h.and_then(|h| h.cast.map(|c| c.finish)).unwrap_or(0),
                spin: h.is_some_and(|h| h.spin.is_some()),
                dash: h.is_some_and(|h| h.runtime.dash.is_some()),
                garen_q_active: h
                    .is_some_and(|h| h.champion == Champion::Garen && h.q_until > self.tick())
                    || v.swing.is_some_and(|s| s.garen_q_rank.is_some()),
                marked,
                id,
                monster: v.monster,
                pet: v.pet,
                empowered: v.empowered,
                owner: v.owner.and_then(|id| self.visible_id(team, id)),
                site: v.site,
                lane: v.lane,
                attackable,
                vulnerable,
                in_range: attackable
                    && (v.pos - u.pos).len2() <= (u.radius + me.range + v.radius).powi(2),
                effects: self.effects(team, v, h),
                moving: v.pos - v.previous,
                windup: v.swing.map_or(0, |s| s.finish),
                target: v.swing.and_then(|s| self.visible_id(team, s.target)),
                mana: h.map_or(0., |h| h.mana),
                max_mana: h.map_or(0., |h| h.max_mana),
                seat: v.seat,
                kind: v.kind,
                team: v.team,
                pos: v.pos,
                hp: v.hp,
                max_hp: v.max_hp,
                radius: v.radius,
                level: h.map_or_else(
                    || {
                        if v.kind == Kind::Monster
                            && let Some(i) = v.site
                            && let Some(b) = &self.s.battle
                        {
                            b.jungle.camps[i as usize].level
                        } else {
                            0
                        }
                    },
                    |x| x.level,
                ),
                champion: h.map(|x| x.champion),
            });
        }
        units.sort_unstable_by_key(|u| u.id);
        let stream = &self.s.events[team.side()];
        let first = stream.log.front().map_or(stream.next, |e| e.id);
        let skip = after
            .saturating_add(1)
            .saturating_sub(first)
            .min(stream.log.len() as u64) as usize;
        let kills = std::array::from_fn(|side| {
            self.s.heroes[side * 5..side * 5 + 5]
                .iter()
                .map(|h| h.kills)
                .sum()
        });
        Ok(Frame {
            kills,
            ally_ultimate_ready: self.ally_ultimate_ready(team),
            route: self.key,
            tick: self.tick(),
            seat,
            me,
            units,
            tab,
            last_seen: self.seen_positions(team),
            projectiles: self.projectile_view(team),
            areas: self.area_view(team),
            drakes: self
                .s
                .battle
                .as_ref()
                .map_or([[0; 6]; 2], |b| b.jungle.drakes),
            grubs: self.s.battle.as_ref().map_or([0; 2], |b| b.jungle.grubs),
            events: stream.log.iter().skip(skip).copied().collect(),
            first_event: first,
            next_event: stream.next,
            winner: self.winner(),
            truncated: self.truncated(),
        })
    }
    pub fn step_ticks(&mut self, count: u32) -> Result<u32, Reject> {
        if self.s.paused {
            return Err(Reject::Paused);
        }
        let before = self.tick();
        for _ in 0..count {
            if self.done() {
                break;
            }
            self.advance()?;
        }
        Ok(self.tick() - before)
    }
    // Only arbitrate seats that simultaneously target each other. Keep all
    // commands of a seat in sequence, including learn + cast in the same tick.
    // This changes neither future tickets nor the RNG used by combat.
    fn arbitrate_casts(&mut self) {
        let t = self.s.tick;
        if self.s.pending.get(1).is_none_or(|c| c.tick != t) {
            return;
        }
        let mut aims = [0u16; SEATS];
        let mut conflict = 0u16;
        let mut n = 0;
        for c in self.s.pending.iter().take_while(|c| c.tick == t) {
            n += 1;
            if let CommandKind::Cast {
                target: Some(id), ..
            } = c.kind
                && let Some(other) = self.s.units.get(id).and_then(|u| u.seat)
                && other != c.seat
            {
                aims[c.seat as usize] |= 1 << other;
                if aims[other as usize] & (1 << c.seat) != 0 {
                    conflict |= (1 << other) | (1 << c.seat);
                }
            }
        }
        if conflict == 0 {
            return;
        }
        let salt = crate::settle::permute(self.s.cfg.seed ^ u64::from(t).rotate_left(32));
        let mut seats: Vec<u8> = (0..SEATS as u8)
            .filter(|s| conflict & (1 << s) != 0)
            .collect();
        let mut rank = std::array::from_fn::<_, SEATS, _>(|i| i as u8);
        let positions = seats.clone();
        seats.sort_unstable_by_key(|s| crate::settle::permute(salt ^ u64::from(*s)));
        for (seat, pos) in seats.into_iter().zip(positions) {
            rank[seat as usize] = pos;
        }
        self.s.pending.make_contiguous()[..n]
            .sort_unstable_by_key(|c| (rank[c.seat as usize], c.seq));
    }
    fn advance(&mut self) -> Result<(), Reject> {
        let tick = self.tick();
        self.dispatch.finish()?;
        self.trace.clear();
        self.ends.clear();
        self.dispatch.begin();
        let mut dirty = self.s.effects.upkeep(tick, &mut self.s.units);
        while dirty != 0 {
            self.refresh_stats(dirty.trailing_zeros() as usize);
            dirty &= dirty - 1;
        }
        self.s
            .barriers
            .retain(|b| b.expires > tick && b.capacity > 0.);
        self.s.zones.retain(|z| z.until > tick);
        let map_changed = self.map_upkeep();
        let moved = self.upkeep() || map_changed;
        self.reaction_clocks();
        self.expire_forms();
        self.advance_phases();
        self.ready_shields();
        self.dispatch_ended_effects()?;
        if moved {
            self.rebuild_index()
        }
        if matches!(self.s.cfg.map, MapKind::Teamfight | MapKind::Barrage) {
            self.load_case_orders()
        }
        self.arbitrate_casts();
        while self.s.pending.front().is_some_and(|c| c.tick == tick) {
            let c = self.s.pending.pop_front().unwrap();
            let result = self.apply(c);
            let source = Some(self.actor(c.seat));
            self.s.events[Team::of(c.seat).side()].push(Event {
                id: 0,
                tick,
                seq: Some(c.seq),
                kind: result.map_or_else(EventKind::Rejected, |_| EventKind::Applied),
                source,
                target: None,
                value: 0.,
            });
        }
        self.progress()?;
        self.dispatch_ended_effects()?;
        self.dispatch.finish()?;
        self.s.closed_event = self.s.event_serial;
        self.s.tick += 1;
        self.record_sight();
        if let Some(log) = &mut self.replay_log {
            log.capture(tick, &self.trace, &self.s.events)?;
        }
        self.account();
        Ok(())
    }
    /// Same-build diagnostics only. Use replay_digest for verified recordings
    /// across builds: this hash includes source identity and the snapshot layout.
    pub fn hash(&self) -> [u8; 32] {
        let mut state = self.s.clone();
        state.units.canonicalize();
        state.magic.flights.canonicalize();
        let payload = bincode::serialize(&state).expect("fixed state schema");
        Sha256::new()
            .chain_update(self.rules.hash)
            .chain_update(payload)
            .finalize()
            .into()
    }
    pub fn snapshot(&self) -> Result<Vec<u8>, Reject> {
        self.dispatch.finish()?;
        let payload = bincode::serialize(&self.s).map_err(|_| Reject::InvalidSnapshot)?;
        if payload.len() as u64 > SNAP_LIMIT {
            return Err(Reject::Capacity);
        }
        let mut bytes = Vec::with_capacity(HEADER + payload.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend(version::R.to_le_bytes());
        bytes.extend(version::FINGERPRINT);
        bytes.extend(Sha256::digest(&payload));
        bytes.extend(payload);
        Ok(bytes)
    }
    /// Snapshots are for the trusted match host. Never accept arbitrary files from controller traffic.
    pub fn restore(key: Route, bytes: &[u8]) -> Result<Self, Reject> {
        Self::restore_using(key, bytes, shared_rules())
    }
    pub(crate) fn restore_using(
        key: Route,
        bytes: &[u8],
        rules: Arc<Rules>,
    ) -> Result<Self, Reject> {
        if key.generation == 0
            || bytes.len() < HEADER
            || bytes.len() as u64 > SNAP_LIMIT + HEADER as u64
            || !bytes.starts_with(MAGIC)
        {
            return Err(Reject::InvalidSnapshot);
        }
        if bytes[4..8] != version::R.to_le_bytes() || bytes[8..40] != version::FINGERPRINT {
            return Err(Reject::WrongVersion);
        }
        if bytes[40..HEADER] != Sha256::digest(&bytes[HEADER..])[..] {
            return Err(Reject::InvalidSnapshot);
        }
        let s: State = bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .with_limit(SNAP_LIMIT)
            .reject_trailing_bytes()
            .deserialize(&bytes[HEADER..])
            .map_err(|_| Reject::InvalidSnapshot)?;
        if !s.consistent(&rules) {
            return Err(Reject::InvalidSnapshot);
        }
        Ok(Self::from_state(key, s, rules))
    }
}
