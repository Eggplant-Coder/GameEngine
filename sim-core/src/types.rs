use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScoreView {
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub cs: u32,
    pub items: [u16; 6],
}
pub const SEATS: usize = 10;
pub const HZ: u32 = 60;
pub const SAMPLE_HZ: u32 = 8;
pub const DT: f64 = 1.0 / HZ as f64;
pub const HALF: f64 = 7425.;
pub fn is_decision(t: u32) -> bool {
    (t % HZ) * SAMPLE_HZ % HZ < SAMPLE_HZ
}
pub fn interval(t: u32) -> u32 {
    (HZ - (t % HZ) * SAMPLE_HZ % HZ).div_ceil(SAMPLE_HZ)
}
pub fn at(seconds: f64) -> u32 {
    (seconds * HZ as f64 - 1e-8).ceil().max(0.) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
impl Point {
    pub const ZERO: Self = Self::new(0., 0.);
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn dot(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y
    }
    pub fn len2(self) -> f64 {
        self.dot(self)
    }
    pub fn len(self) -> f64 {
        self.len2().sqrt()
    }
    pub fn distance(self, b: Self) -> f64 {
        (self - b).len()
    }
    pub fn unit(self) -> Self {
        let n = self.len();
        if n > 1e-9 {
            self * (1. / n)
        } else {
            Self::ZERO
        }
    }
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }
    pub fn valid(self) -> bool {
        self.x.abs() <= HALF && self.y.abs() <= HALF
    }
    pub fn towards(self, to: Self, step: f64) -> Self {
        let d = to - self;
        let n = d.len();
        if n <= step {
            to
        } else {
            self + d * (step.max(0.) / n)
        }
    }
}
impl Add for Point {
    type Output = Point;
    fn add(self, b: Self) -> Self {
        Self::new(self.x + b.x, self.y + b.y)
    }
}
impl Sub for Point {
    type Output = Point;
    fn sub(self, b: Self) -> Self {
        Self::new(self.x - b.x, self.y - b.y)
    }
}
impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Route {
    pub match_id: u32,
    pub generation: u32,
}
impl Route {
    pub const fn new(match_id: u32, generation: u32) -> Self {
        Self {
            match_id,
            generation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId {
    pub slot: u32,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    Blue,
    Red,
    Neutral,
}
impl Team {
    pub fn of(seat: u8) -> Self {
        if seat < 5 { Self::Blue } else { Self::Red }
    }
    pub fn side(self) -> usize {
        self as usize
    }
    pub fn opp(self) -> Self {
        match self {
            Self::Blue => Self::Red,
            Self::Red => Self::Blue,
            _ => Self::Neutral,
        }
    }
    pub fn bit(self) -> u8 {
        1 << self.side()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Q,
    W,
    E,
    R,
}
impl Slot {
    pub const ALL: [Self; 4] = [Self::Q, Self::W, Self::E, Self::R];
    pub fn index(self) -> usize {
        self as usize
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Champion {
    Ashe,
    Garen,
    MasterYi,
    Ahri,
    Leona,
    Ezreal,
    Darius,
    Vi,
    Lux,
    Morgana,
}
impl Champion {
    pub const ALL: [Self; SEATS] = [
        Self::Ashe,
        Self::Garen,
        Self::MasterYi,
        Self::Ahri,
        Self::Leona,
        Self::Ezreal,
        Self::Darius,
        Self::Vi,
        Self::Lux,
        Self::Morgana,
    ];
    pub fn key(self) -> &'static str {
        [
            "ashe", "garen", "masteryi", "ahri", "leona", "ezreal", "darius", "vi", "lux",
            "morgana",
        ][self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapKind {
    Fixture,
    Rift,
    Teamfight,
    Barrage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub seed: u64,
    pub map: MapKind,
    pub roster: [Champion; SEATS],
    pub limit: u32,
}
impl Config {
    pub const fn fixture(seed: u64) -> Self {
        Self {
            seed,
            map: MapKind::Fixture,
            roster: Champion::ALL,
            limit: HZ * 3600,
        }
    }
    pub const fn rift(seed: u64) -> Self {
        Self {
            map: MapKind::Rift,
            ..Self::fixture(seed)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CommandKind {
    Hold,
    Stop,
    Move(Point),
    AttackMove(Point),
    Attack(EntityId),
    Learn(Slot),
    Cast {
        slot: Slot,
        point: Point,
        target: Option<EntityId>,
    },
    Buy(u16),
    Sell(u8),
    UseItem {
        slot: u8,
        point: Point,
    },
    Recall,
    Flash(Point),
    Heal(Point),
    Smite(EntityId),
    Ward(Point),
}
impl CommandKind {
    pub fn point(self) -> Option<Point> {
        match self {
            Self::Move(p)
            | Self::Ward(p)
            | Self::Flash(p)
            | Self::Heal(p)
            | Self::AttackMove(p)
            | Self::Cast { point: p, .. }
            | Self::UseItem { point: p, .. } => Some(p),
            _ => None,
        }
    }
    pub fn target(self) -> Option<EntityId> {
        match self {
            Self::Attack(id)
            | Self::Smite(id)
            | Self::Cast {
                target: Some(id), ..
            } => Some(id),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub route: Route,
    pub seat: u8,
    pub tick: u32,
    pub seq: u64,
    pub kind: CommandKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permit {
    pub(crate) route: Route,
    pub(crate) seat: u8,
    pub(crate) epoch: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub seq: u64,
    pub scheduled_tick: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reject {
    StaleWorld,
    WrongSeat,
    BadSeat,
    Past,
    Duplicate,
    InvalidPoint,
    InvalidTarget,
    OutOfRange,
    Dead,
    Unavailable,
    UnknownItem,
    InsufficientGold,
    Full,
    NoSkillPoint,
    Unlearned,
    Cooldown,
    NoResource,
    Disabled,
    InvalidSnapshot,
    WrongVersion,
    InvalidConfig,
    Capacity,
    TooFarAhead,
    Terminal,
    Paused,
    MissingInput,
    InvalidCommand,
}
impl std::fmt::Display for Reject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Reject {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Idle,
    Move(Point),
    AttackMove(Point),
    Attack(EntityId),
}
pub use crate::catalog::{Kind, TargetKinds, UnitGroup};
impl Kind {
    pub fn structure(self) -> bool {
        self.group() == UnitGroup::Structure
    }
    pub fn minion(self) -> bool {
        self.group() == UnitGroup::Minion
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EventKind {
    Applied,
    Rejected(Reject),
    Basic,
    Release(Slot),
    Hit,
    Death,
    Respawn,
    Purchase,
    Item,
    Sale,
    Learned(Slot),
    Recall,
    Returned,
    Interrupted,
    Gold,
    Level,
    Victory,
    Ward,
    Flash,
    Heal,
    Smite,
    Objective,
    Herald,
    CampReset,
    /// A champion completed its basic attack windup. Damage may arrive later.
    BasicRelease,
    /// Lane CS confirmation. The value mirrors the Gold event, not extra income.
    LastHit,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: u64,
    pub tick: u32,
    pub seq: Option<u64>,
    pub kind: EventKind,
    pub source: Option<EntityId>,
    pub target: Option<EntityId>,
    pub value: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabInventory {
    pub champion: Option<Champion>,
    pub items: [u16; 6],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub kills: [u32; 2],
    /// Absolute seat bits for this team's learned, cooldown-ready ultimates only.
    pub ally_ultimate_ready: u16,
    pub route: Route,
    pub tick: u32,
    pub seat: u8,
    pub me: HeroView,
    pub units: Vec<UnitView>,
    pub tab: [TabInventory; SEATS],
    pub last_seen: Vec<LastSeen>,
    pub projectiles: Vec<ProjectileView>,
    pub areas: Vec<AreaView>,
    pub drakes: [[u8; 6]; 2],
    pub grubs: [u8; 2],
    pub events: Vec<Event>,
    pub next_event: u64,
    pub first_event: u64,
    pub winner: Option<Team>,
    pub truncated: bool,
}
/// Render timing for visible casts, including attacks with a delayed area hit.
/// Only a facing vector is shared, never the aimed world point or target ID.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CastPose {
    pub slot: Slot,
    pub start: u32,
    pub finish: u32,
    pub facing: Option<Point>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitView {
    pub score: Option<ScoreView>,
    pub ms: f64,
    pub attack_speed: f64,
    pub ad: f64,
    pub armor: f64,
    pub mr: f64,
    pub range: f64,
    pub casting: Option<Slot>,
    pub release: u32,
    pub spin: bool,
    pub dash: bool,
    pub garen_q_active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast_pose: Option<CastPose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_buff: Option<Slot>,
    pub marked: u8,
    pub id: EntityId,
    pub seat: Option<u8>,
    pub kind: Kind,
    pub team: Team,
    pub pos: Point,
    pub hp: f64,
    pub max_hp: f64,
    pub radius: f64,
    pub level: u8,
    pub champion: Option<Champion>,
    pub mana: f64,
    pub max_mana: f64,
    pub attackable: bool,
    pub in_range: bool,
    pub vulnerable: bool,
    pub monster: Option<crate::MonsterKind>,
    pub site: Option<u8>,
    pub pet: Option<crate::PetKind>,
    pub empowered: bool,
    pub owner: Option<EntityId>,
    pub lane: Option<u8>,
    pub effects: Effects,
    pub moving: Point,
    pub windup: u32,
    pub target: Option<EntityId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroView {
    pub recasts: u8,
    pub recast_until: u32,
    pub recast_ready: u32,
    pub charge_start: Option<u32>,
    pub stance: u32,
    pub stacks: u8,
    pub ward_next: u32,
    pub smite_next: u32,
    pub e_next: u32,
    pub crit: f64,
    pub bonus_ad: f64,
    pub id: EntityId,
    pub pos: Point,
    pub hp: f64,
    pub mana: f64,
    pub max_mana: f64,
    pub gold: f64,
    pub rank: [u8; 4],
    pub ready: [u32; 4],
    pub items: [u16; 6],
    pub last_seq: u64,
    pub item_ready: [u32; 6],
    pub treats: u8,
    pub actions: Actions,
    pub flash_ready: u32,
    pub heal_ready: u32,
    pub smite_ready: u32,
    pub ward_ready: u32,
    pub eye: u32,
    pub wards: u8,
    pub smites: u8,
    pub focus: u8,
    pub e_charges: u8,
    pub casting: Option<Slot>,
    pub release: u32,
    pub respawn: u32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub cs: u32,
    pub ap: f64,
    pub mr: f64,
    pub max_hp: f64,
    pub level: u8,
    pub next_level_xp: f64,
    pub order: Order,
    pub recall_until: u32,
    pub attacks_at: u32,
    pub skill_points: u8,
    pub xp: f64,
    pub ad: f64,
    pub armor: f64,
    pub ms: f64,
    pub attack_speed: f64,
    pub range: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LastSeen {
    pub seat: u8,
    pub pos: Point,
    pub hp: f64,
    pub level: u8,
    pub tick: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Actions {
    pub locomotion: bool,
    pub attack: bool,
    pub shop: bool,
    pub recall: bool,
    pub learn: [bool; 4],
    pub cast: [bool; 4],
    pub flash: bool,
    pub heal: bool,
    pub smite: bool,
    pub ward: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ProjectileKind {
    Spell(Champion, Slot),
    Attack,
    Volley,
    Flurry,
    Crystal,
    Hawk,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectileView {
    pub owner: Option<EntityId>,
    pub team: Team,
    pub pos: Point,
    pub dir: Point,
    pub speed: f64,
    pub radius: f64,
    pub kind: ProjectileKind,
    pub target: Option<EntityId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaView {
    pub team: Team,
    pub center: Point,
    pub radius: f64,
    pub until: u32,
    pub kind: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Effects {
    pub shield: f64,
    pub magic_shield: f64,
    pub stunned: u32,
    pub silenced: u32,
    pub rooted: u32,
    pub slowed: u32,
    pub haste: u32,
    pub red: u32,
    pub blue: u32,
    pub baron: u32,
    pub elder: u32,
    pub revealed: u32,
}

/// Private coordinator view. Only the selected seats are present, and every
/// position, shot, event and area is from the selected team's sight.
#[derive(Serialize)]
pub struct TeamFrame {
    pub shared: Frame,
    pub actors: [Option<HeroView>; SEATS],
    pub range: Vec<u32>,
}
