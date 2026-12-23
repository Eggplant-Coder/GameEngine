//! Static effect schema shared between the content compiler and the two runtimes.
//! JSON names are authoring keys. A validated binding is selected by a typed
//! trigger in its owning spell/item, never by comparing names in the world loop.
use crate::{
    catalog::School,
    clock::{TICK_MS, ms},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    OnProjectileArrival,
    OnRecast,
    OnProjectileHit,
    OnUse,
    OnPhysicalDamage,
    OnAbilityDamage,
    OnSpinThreshold,
    OnBleedHit,
    OnFullBleedOrExecution,
    OnAreaPulse,
    WhileInsideArea,
    OnAreaEnd,
    OnHit,
    OnCriticalHit,
    OnBasicAttack,
    OnEmpoweredHit,
    OnNextAttack,
    OnCast,
    OnRelease,
    OnArrival,
    OnTrail,
    OnAreaHit,
    OnImpact,
    OnRegenPulse,
    OnKill,
    OnSpinHit,
    OnMaxStacks,
    OnMarkDetonate,
    OnChannel,
    WhileChanneling,
    OnTakedown,
    OnMinionOrMonsterKill,
    OnReturnHit,
    OnSpellHit,
    OnMark,
    OnLastChampionHit,
    OnCenterHit,
    OnSpellDetonate,
    OnMinorHit,
    OnOuterHit,
    OnStats,
    OnPull,
    OnExecution,
    OnDashHit,
    OnInterrupted,
    OnPathHit,
    OnBeamCast,
    OnShieldPass,
    OnSiphon,
    OnTetherHit,
    WhileTethered,
    OnTetherEnd,
    OnPurchase,
    OnHitReceived,
    OnDamage,
    OnLowHealth,
    OnCombat,
    WhileInCombat,
    OutOfCombat,
    OnDamageReceived,
    OnChampionHit,
    OnProc,
    OnLifesteal,
    OnMonsterHit,
    OnCampKill,
    OnSmite,
    OnChargedHit,
    InBrush,
    // Only used when the plural, ordered form is supplied.
    Multiple,
}
fn plural() -> Trigger {
    Trigger::Multiple
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    Hero,
    Minion,
    Monster,
    HealthLost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trajectory {
    #[default]
    Linear,
    Homing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightMode {
    #[default]
    Direct,
    Ground,
    Fan,
    Return,
    ReturnShield,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    #[default]
    Collision,
    Nearby,
    MarkedFirst,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileSpec {
    pub trajectory: Trajectory,
    #[serde(default)]
    pub mode: FlightMode,
    #[serde(default)]
    pub selection: Selection,
    #[serde(default)]
    pub once_per_cast: bool,
    #[serde(default)]
    pub on_hit: bool,
    /// Ground shots only. Speed and a fixed travel deadline are exclusive.
    #[serde(default)]
    pub travel_ms: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    CastPoint,
    LastChampion,
    HitTarget,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Circle,
    Ring {
        inner_radius: f64,
        delay_ms: u32,
        target_rehit_lock_ms: u32,
        credit_radius: f64,
    },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DelayFrom {
    #[default]
    Release,
    CastStart,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recipient {
    Owner,
    HitTarget,
    EnemyHero,
    AreaEnemies,
    Ground,
    AllyHero,
    Attacker,
    Minion,
    Monster,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timing {
    Once,
    Duration,
    Periodic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Target,
    SourceTarget,
    Independent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reapply {
    AddStackAndRefresh,
    ExtendDuration,
    Refresh,
    NewInstance,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stacking {
    pub scope: Scope,
    pub max: u8,
    pub on_reapply: Reapply,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectDefinition {
    pub key: String,
    #[serde(default = "plural")]
    pub trigger: Trigger,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    pub target: Recipient,
    pub timing: Timing,
    #[serde(default)]
    pub duration_ms: u32,
    #[serde(default)]
    pub duration_by_rank_ms: Vec<u32>,
    #[serde(default)]
    pub interval_ms: u32,
    #[serde(default)]
    pub first_pulse_ms: u32,
    #[serde(default)]
    pub stacking: Option<Stacking>,
    #[serde(default)]
    pub cooldown_ms: u32,
    #[serde(default)]
    pub radius: f64,
    pub basic_effects: Vec<BasicEffect>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum BasicEffect {
    SendProjectile(ProjectileSpec),
    CreateArea(AreaDefinition),
    EndArea {},
    QueryArea {
        shape: Shape,
        delay_ms: u32,
        #[serde(default)]
        delay_from: DelayFrom,
    },
    Ray {},
    GainStacks {
        amount: u16,
        #[serde(default)]
        large_amount: Option<u16>,
    },
    ScaleCooldown {
        stack_step: u16,
        multiplier_per_step: f64,
    },
    Dash {
        destination: Destination,
    },
    Blink {},
    EmpowerAttack {
        reset_attack: bool,
        #[serde(default)]
        cone: bool,
    },
    // Additional operations used by equipment. Cooldowns and pulse clocks
    // belong to the binding, while each operation owns its actual coefficients.
    DamageRamp {
        power: f64,
        interval_ms: u32,
        max_stacks: u8,
    },
    HealthRegen {
        hp5: f64,
        interval_ms: u32,
        melee: f64,
        ranged: f64,
    },
    ResourceRegen {
        mana: f64,
        in_combat: f64,
        no_mana_ratio: f64,
        interval_ms: u32,
    },
    PlaceWard(WardSpec),
    UseLimit {
        once: bool,
    },
    BonusHealthAmp {
        per_hp: f64,
        cap: f64,
    },
    MinionScale {
        ratio: f64,
    },
    RangedScale {
        ratio: f64,
    },
    RangedDuration {
        ms: u32,
    },
    HealthThreshold {
        fraction: f64,
    },
    Overheal {
        overheal_low: f64,
        overheal_high: f64,
        from_level: u8,
        to_level: u8,
    },
    CombatGrace {
        ms: u32,
    },
    CombatDelay {
        ms: u32,
        initial_ms: u32,
    },
    CurrentHealthDamage {
        melee: f64,
        ranged: f64,
        non_hero_cap: f64,
    },
    LevelShield {
        low: f64,
        high: f64,
        from_level: u8,
        to_level: u8,
    },
    ChargeOnContact {
        magic: u8,
        control: u8,
        magic_lockout_ms: u32,
    },
    Bounce {
        unused_bonus: f64,
        delay_ms: u32,
    },
    LevelDamage {
        damage_type: School,
        kraken_low: f64,
        kraken_high: f64,
        from_level: u8,
        to_level: u8,
        missing_hp_multiplier: f64,
    },
    BindCompanion {},
    Recharge {
        amount: u8,
        limit: u8,
        interval_ms: u32,
    },
    CompanionProgress(CompanionProgress),
    Hunt {
        outgoing: f64,
        incoming: f64,
    },
    CompanionStrike(CompanionStrike),
    CampReward(CampReward),
    SmiteUpgrade(SmiteUpgrade),
    Damage {
        damage_type: School,
        amount: Formula,
    },
    Heal {
        #[serde(deserialize_with = "read_amount")]
        amount: Formula,
    },
    Shield {
        kind: ShieldKind,
        amount: Formula,
    },
    Counter {},
    Threshold {
        hits: u8,
    },
    TargetCap {
        max: u8,
    },
    Vision {
        radius: f64,
    },
    AmplifySlow {
        multiplier: f64,
    },
    DistanceStun {
        min_ms: u32,
        ms_per_unit: f64,
    },
    GainResists {
        limit: u16,
        per_stack: f64,
    },
    CooldownRefund {
        #[serde(default)]
        flat_ms: u32,
        #[serde(default)]
        fraction: f64,
    },
    ExtendDuration {
        ms: u32,
    },
    ConvertDamage {
        damage_type: School,
    },
    RestoreMana {
        amount: f64,
        refund_cost: bool,
    },
    RefundManaFraction {
        fraction: f64,
    },
    RefreshMark {
        radius: f64,
    },
    Control {
        kind: ControlKind,
    },
    ModifyStat {
        stat: StatChange,
        values: Vec<f64>,
    },
    ApplyMaxStacks {
        effect_ref: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControlKind {
    KnockDown,
    RevealDuringDash,
    Root,
    Stun,
    Silence,
    Charm,
    Fear,
    KnockUp,
    Reveal,
    Ghost,
    SlowImmunity,
    CleanseSlow,
    ControlImmunity,
    Stasis,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShieldKind {
    All,
    Magic,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum StatChange {
    AbilityPower,
    ArmorReduction,
    AttackDamageBonus,
    Slow,
    MoveSpeed,
    DecayingMoveSpeed,
    AttackSpeed,
    ArmorPenetration,
    Tenacity,
    DamageReduction,
    MaxHealthRegenPercentPer5,
    InitialReduction,
    TurretScale,
    FlatMoveSpeed,
    BaseAttackDamageRatio,
    MagicResist,
    HealingReduction,
    Resistances,
    BonusResistRatio,
    FlatReduction,
    ReductionLimit,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WardSpec {
    pub health: f64,
    pub range: f64,
    pub bounty: f64,
    pub regen_delay_ms: u32,
    pub regen_interval_ms: u32,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionProgress {
    pub first_ms: u32,
    pub interval_ms: u32,
    pub evolved_ms: u32,
    pub upgrade: u8,
    pub evolve: u8,
    pub bonus_gold: f64,
    pub final_cost: u8,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionStrike {
    pub damage_type: School,
    pub base: f64,
    pub growth: f64,
    pub bonus_ad: f64,
    pub ap: f64,
    pub bonus_resist: f64,
    pub bonus_hp: f64,
    pub heal: f64,
    pub heal_growth: f64,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampReward {
    pub xp: f64,
    pub first_xp: f64,
    pub delay_ms: u32,
    pub hp: f64,
    pub hp_per_level: f64,
    pub hp_max_level: u8,
    pub mana: f64,
    pub mana_per_level: f64,
    pub missing_multiplier: f64,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmiteUpgrade {
    pub champion_damage: f64,
    pub upgraded_damage: f64,
    pub evolved_damage: f64,
}

fn one() -> f64 {
    1.
}

/// The caller supplies source attributes at cast or application time and target
/// health at the corresponding contact. Store the evaluated number for a DoT.
#[derive(Debug, Default, Clone, Copy)]
pub struct Inputs {
    pub rank: u8,
    pub level: u8,
    pub missing_hp: f64,
    pub bonus_hp: f64,
    pub owner_max_hp: f64,
    pub damage_dealt: f64,
    pub non_hero: bool,
    pub ad: f64,
    pub base_ad: f64,
    pub bonus_armor: f64,
    pub bonus_ad: f64,
    pub ap: f64,
    pub max_hp: f64,
    pub missing_fraction: f64,
    pub monster: bool,
    pub stacks: u8,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formula {
    #[serde(default)]
    pub ap_by_rank: Vec<f64>,
    #[serde(default)]
    pub missing_hp_cap: Option<f64>,
    #[serde(default)]
    pub base_ad: f64,
    #[serde(default)]
    pub bonus_armor: f64,
    #[serde(default)]
    pub ad_by_rank: Vec<f64>,
    #[serde(default)]
    pub missing_hp_by_rank: Vec<f64>,
    #[serde(default)]
    pub max_hp_by_rank: Vec<f64>,
    #[serde(default)]
    pub monster_bonus_by_rank: Vec<f64>,
    #[serde(default)]
    pub bonus_hp: f64,
    #[serde(default)]
    pub owner_max_hp: f64,
    #[serde(default)]
    pub hp_per_bonus_ad: f64,
    #[serde(default)]
    pub damage_dealt: f64,
    #[serde(default)]
    pub non_hero_cap: Option<f64>,
    #[serde(default)]
    pub by_rank: Vec<f64>,
    #[serde(default)]
    pub by_level: Vec<f64>,
    #[serde(default)]
    pub ad: f64,
    #[serde(default)]
    pub bonus_ad: f64,
    #[serde(default)]
    pub ap: f64,
    #[serde(default)]
    pub target_max_hp: f64,
    #[serde(default)]
    pub missing_hp_multiplier: f64,
    #[serde(default = "one")]
    pub monster_multiplier: f64,
    #[serde(default)]
    pub monster_cap: Option<f64>,
    #[serde(default)]
    pub monster_bonus: f64,
    #[serde(default)]
    pub per_stack: bool,
}

// JSON also accepts a fixed heal amount. Binary packs always contain the
// normalized formula, never an untagged enum that would require deserialize_any.
fn read_amount<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Formula, D::Error> {
    if !d.is_human_readable() {
        return Formula::deserialize(d);
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Amount {
        Fixed(f64),
        Full(Box<Formula>),
    }
    match Amount::deserialize(d)? {
        Amount::Fixed(n) => Ok(Formula::fixed(n)),
        Amount::Full(f) => Ok(*f),
    }
}

fn value(a: &[f64], index: u8) -> f64 {
    if a.is_empty() {
        0.
    } else {
        a[usize::from(index.saturating_sub(1)).min(a.len() - 1)]
    }
}
pub(crate) fn valid_values(a: &[f64], size: usize) -> bool {
    (a.len() == 1 || a.len() == size) && a.iter().all(|x| x.is_finite() && *x >= 0.)
}

/// Values available from a particular application site, in addition to
/// constants and rank tables. Only used when validating a content pack.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operand {
    BaseAd,
    BonusArmor,
    Level,
    Ad,
    BonusAd,
    Ap,
    MaxHp,
    MissingHp,
    MissingFraction,
    OwnerHp,
    BonusHp,
    DamageDealt,
    Monster,
    NonHero,
    Stacks,
}

impl Formula {
    pub(crate) fn accepts(&self, inputs: &[Operand]) -> bool {
        use Operand::*;
        let has = |input| inputs.contains(&input);
        (self.by_level.is_empty() || has(Level))
            && (self.ad_by_rank.is_empty() && self.ad == 0. || has(Ad))
            && (self.base_ad == 0. || has(BaseAd))
            && (self.bonus_armor == 0. || has(BonusArmor))
            && (self.bonus_ad == 0. || has(BonusAd))
            && (self.ap == 0. && self.ap_by_rank.is_empty() || has(Ap))
            && (self.hp_per_bonus_ad == 0. || has(BonusAd) && has(MaxHp))
            && (self.max_hp_by_rank.is_empty() && self.target_max_hp == 0. || has(MaxHp))
            && (self.missing_hp_by_rank.is_empty() || has(MissingHp))
            && (self.missing_hp_multiplier == 0. || has(MissingFraction))
            && (self.owner_max_hp == 0. || has(OwnerHp))
            && (self.bonus_hp == 0. || has(BonusHp))
            && (self.damage_dealt == 0. || has(DamageDealt))
            && (self.non_hero_cap.is_none() || has(NonHero))
            && (self.monster_multiplier == 1.
                && self.monster_bonus == 0.
                && self.monster_bonus_by_rank.is_empty()
                && self.monster_cap.is_none()
                || has(Monster))
            && self.per_stack == has(Stacks)
    }

    // Flurry splits weapon damage across arrows. Only a total-AD ratio is used.
    pub(crate) fn only_attack_ratio(&self) -> bool {
        self.by_rank.is_empty() && self.accepts(&[Operand::Ad])
    }
    pub fn fixed(n: f64) -> Self {
        Self {
            by_rank: vec![n],
            monster_multiplier: 1.,
            ..Self::default()
        }
    }
    pub fn attack_ratio(&self, rank: u8) -> f64 {
        self.ad + value(&self.ad_by_rank, rank)
    }
    pub(crate) fn valid(&self, ranks: usize) -> bool {
        let tables = [
            &self.by_rank,
            &self.ad_by_rank,
            &self.ap_by_rank,
            &self.missing_hp_by_rank,
            &self.max_hp_by_rank,
            &self.monster_bonus_by_rank,
        ];
        tables
            .iter()
            .all(|a| a.is_empty() || valid_values(a, ranks))
            && (self.by_level.is_empty() || valid_values(&self.by_level, 18))
            && (self.by_rank.is_empty() || self.by_level.is_empty())
            && (self.ad_by_rank.is_empty() || self.ad == 0.)
            && (self.ap_by_rank.is_empty() || self.ap == 0.)
            && self
                .missing_hp_cap
                .is_none_or(|cap| cap.is_finite() && cap >= 1. && self.missing_hp_multiplier > 0.)
            && (self.max_hp_by_rank.is_empty() || self.target_max_hp == 0.)
            && (self.monster_bonus_by_rank.is_empty() || self.monster_bonus == 0.)
            && [
                self.ad,
                self.ap,
                self.bonus_ad,
                self.target_max_hp,
                self.missing_hp_multiplier,
                self.monster_multiplier,
                self.monster_bonus,
                self.damage_dealt,
                self.hp_per_bonus_ad,
                self.base_ad,
                self.bonus_armor,
                self.owner_max_hp,
                self.bonus_hp,
            ]
            .into_iter()
            .all(|n| n.is_finite() && n >= 0.)
            && [self.monster_cap, self.non_hero_cap]
                .into_iter()
                .flatten()
                .all(|cap| cap.is_finite() && cap > 0.)
            && (tables.iter().any(|v| !v.is_empty())
                || !self.by_level.is_empty()
                || self.ad > 0.
                || self.base_ad > 0.
                || self.bonus_armor > 0.
                || self.ap > 0.
                || self.bonus_ad > 0.
                || self.target_max_hp > 0.
                || self.owner_max_hp > 0.
                || self.damage_dealt > 0.
                || self.bonus_hp > 0.)
    }
    pub fn eval(&self, ctx: Inputs) -> f64 {
        let mut result = value(&self.by_rank, ctx.rank)
            + value(&self.by_level, ctx.level)
            + self.attack_ratio(ctx.rank) * ctx.ad
            + self.base_ad * ctx.base_ad
            + self.bonus_armor * ctx.bonus_armor
            + self.bonus_ad * ctx.bonus_ad
            + (self.ap + value(&self.ap_by_rank, ctx.rank)) * ctx.ap
            + (self.target_max_hp
                + value(&self.max_hp_by_rank, ctx.rank)
                + self.hp_per_bonus_ad * ctx.bonus_ad)
                * ctx.max_hp
            + value(&self.missing_hp_by_rank, ctx.rank) * ctx.missing_hp
            + self.bonus_hp * ctx.bonus_hp
            + self.owner_max_hp * ctx.owner_max_hp
            + self.damage_dealt * ctx.damage_dealt;
        result *= (1. + self.missing_hp_multiplier * ctx.missing_fraction.clamp(0., 1.))
            .min(self.missing_hp_cap.unwrap_or(f64::INFINITY));
        if self.per_stack {
            result *= f64::from(ctx.stacks);
        }
        if ctx.monster {
            result = result * self.monster_multiplier
                + self.monster_bonus
                + value(&self.monster_bonus_by_rank, ctx.rank);
            if let Some(cap) = self.monster_cap {
                result = result.min(cap);
            }
        }
        if ctx.non_hero
            && let Some(cap) = self.non_hero_cap
        {
            result = result.min(cap);
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Overlap {
    Independent,
    OldestPerCaster,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaDefinition {
    pub shape: Shape,
    pub radius: f64,
    pub duration_ms: u32,
    #[serde(default)]
    pub interval_ms: u32,
    #[serde(default)]
    pub first_pulse_ms: u32,
    pub overlap: Overlap,
}
pub(crate) const MAX_MS: u32 = 14_400_000;

impl AreaDefinition {
    pub fn valid(&self, pulse: bool) -> bool {
        self.radius.is_finite()
            && self.radius > 0.
            && (1..=MAX_MS).contains(&self.duration_ms)
            && if pulse {
                (TICK_MS..=MAX_MS).contains(&self.interval_ms)
                    && self.first_pulse_ms < self.duration_ms
            } else {
                self.interval_ms == 0
                    && self.first_pulse_ms == 0
                    && self.overlap == Overlap::Independent
            }
    }
}

impl EffectDefinition {
    pub fn duration(&self) -> u32 {
        ms(self.duration_ms)
    }
    pub fn duration_at(&self, rank: u8) -> u32 {
        if self.duration_by_rank_ms.is_empty() {
            self.duration()
        } else {
            ms(self.duration_by_rank_ms[usize::from(rank.saturating_sub(1))])
        }
    }
    pub fn damage_school(&self) -> School {
        match &self.basic_effects[0] {
            BasicEffect::Damage { damage_type, .. }
            | BasicEffect::ConvertDamage { damage_type } => *damage_type,
            _ => unreachable!("validated damage"),
        }
    }
    pub fn limit(&self) -> u8 {
        self.stacking.expect("validated stacking").max
    }
    pub fn amount(&self) -> &Formula {
        match &self.basic_effects[0] {
            BasicEffect::Damage { amount, .. }
            | BasicEffect::Heal { amount }
            | BasicEffect::Shield { amount, .. } => amount,
            _ => unreachable!("validated formula"),
        }
    }
    pub fn damage(&self, ctx: Inputs) -> f64 {
        self.amount().eval(ctx)
    }
    pub fn stat(&self, index: u8) -> f64 {
        let BasicEffect::ModifyStat { values, .. } = &self.basic_effects[0] else {
            unreachable!("validated stat")
        };
        value(values, index)
    }
    pub fn modifier(&self, stat: StatChange, index: u8) -> f64 {
        self.basic_effects
            .iter()
            .find_map(|op| match op {
                BasicEffect::ModifyStat { stat: k, values } if *k == stat => {
                    Some(value(values, index))
                }
                _ => None,
            })
            .expect("validated stat")
    }
    pub fn heal(&self) -> f64 {
        self.amount().eval(Inputs::default())
    }
    pub fn radius(&self) -> f64 {
        match self.basic_effects[0] {
            BasicEffect::Vision { radius } | BasicEffect::RefreshMark { radius } => radius,
            _ => unreachable!("validated radius"),
        }
    }
    pub fn slow_multiplier(&self) -> f64 {
        let BasicEffect::AmplifySlow { multiplier } = self.basic_effects[0] else {
            unreachable!("validated boost")
        };
        multiplier
    }
    pub fn distance_stun(&self, distance: f64) -> u32 {
        let BasicEffect::DistanceStun {
            min_ms,
            ms_per_unit,
        } = self.basic_effects[0]
        else {
            unreachable!("validated distance stun")
        };
        crate::clock::at(
            (distance * ms_per_unit).clamp(f64::from(min_ms), f64::from(self.duration_ms)) / 1000.,
        )
    }
    pub fn refund_ticks(&self) -> u32 {
        let BasicEffect::CooldownRefund { flat_ms, .. } = self.basic_effects[0] else {
            unreachable!("validated refund")
        };
        ms(flat_ms)
    }
    pub fn refund_fraction(&self) -> f64 {
        match self.basic_effects[0] {
            BasicEffect::CooldownRefund { fraction, .. }
            | BasicEffect::RefundManaFraction { fraction } => fraction,
            _ => unreachable!("validated refund"),
        }
    }
    pub fn extension(&self) -> u32 {
        self.basic_effects
            .iter()
            .find_map(|op| match op {
                BasicEffect::ExtendDuration { ms: amount } => Some(ms(*amount)),
                _ => None,
            })
            .expect("validated extension")
    }
    pub fn threshold(&self) -> u8 {
        match self.basic_effects[1] {
            BasicEffect::Threshold { hits } => hits,
            BasicEffect::TargetCap { max } => max,
            _ => unreachable!("validated threshold"),
        }
    }
    pub fn gained_resists(&self) -> (u16, f64) {
        let BasicEffect::GainResists { limit, per_stack } = self.basic_effects[0] else {
            unreachable!("validated resistances")
        };
        (limit, per_stack)
    }

    pub(crate) fn valid_header(&self, ranks: usize) -> bool {
        if !self.valid_selector() {
            return false;
        }
        use Timing::*;
        let ranked = !self.duration_by_rank_ms.is_empty();
        if ranked
            && (self.timing != Duration
                || self.duration_ms != 0
                || self.duration_by_rank_ms.len() != ranks
                || !self
                    .duration_by_rank_ms
                    .iter()
                    .all(|t| (1..=MAX_MS).contains(t)))
        {
            return false;
        }
        let lifetime = ranked || (1..=MAX_MS).contains(&self.duration_ms);
        let timed = match self.timing {
            Once => self.duration_ms == 0 && self.stacking.is_none(),
            Duration => lifetime && self.stacking.is_some(),
            Periodic => {
                lifetime
                    && self.stacking.is_some()
                    && (TICK_MS..=MAX_MS).contains(&self.interval_ms)
                    && self.first_pulse_ms >= TICK_MS
                    && self.first_pulse_ms <= self.duration_ms
            }
        };
        if self.key.is_empty()
            || !self
                .key
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            || !timed
            || self.timing != Periodic && (self.interval_ms != 0 || self.first_pulse_ms != 0)
        {
            return false;
        }
        !self.basic_effects.is_empty()
    }
    pub(crate) fn valid_standard_item(&self) -> bool {
        if !self.valid_header(1) || !self.duration_by_rank_ms.is_empty() {
            return false;
        }
        use BasicEffect::*;
        use Recipient::*;
        use Timing::*;
        use Trigger::*;
        match (
            self.trigger,
            self.target,
            self.timing,
            self.stacking,
            self.basic_effects.as_slice(),
        ) {
            (OnUse, Owner, Periodic, Some(p), [Heal { amount }]) => {
                p.scope == Scope::Target
                    && p.on_reapply == Reapply::ExtendDuration
                    && p.max == 1
                    && amount.valid(1)
                    && amount.accepts(&[])
                    && self.heal() > 0.
            }
            (
                OnPhysicalDamage,
                EnemyHero,
                Duration,
                Some(p),
                [
                    ModifyStat {
                        stat: StatChange::ArmorReduction,
                        values,
                    },
                ],
            ) => {
                p.scope == Scope::Target
                    && p.on_reapply == Reapply::AddStackAndRefresh
                    && p.max > 0
                    && valid_values(values, 1)
                    && values[0] > 0.
                    && values[0] * f64::from(p.max) <= 1.
            }
            (
                OnAbilityDamage,
                HitTarget,
                Periodic,
                Some(p),
                [
                    Damage {
                        damage_type: School::Magic,
                        amount,
                    },
                ],
            ) => {
                p.scope == Scope::SourceTarget
                    && p.on_reapply == Reapply::Refresh
                    && p.max == 1
                    && amount.valid(1)
                    && amount.accepts(&[
                        Operand::Level,
                        Operand::Ad,
                        Operand::Ap,
                        Operand::BonusAd,
                        Operand::MaxHp,
                        Operand::MissingFraction,
                        Operand::Monster,
                    ])
            }
            _ => false,
        }
    }
}

pub fn binding(effects: &[EffectDefinition], event: Trigger) -> &EffectDefinition {
    let mut matches = effects
        .iter()
        .filter(|e| e.listens(event) && !e.is_action());
    let first = matches.next().expect("validated binding");
    debug_assert!(
        matches.next().is_none(),
        "ambiguous event: use the operation selector"
    );
    first
}
