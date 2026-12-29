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
    OnProjectileEnd,
    OnCooldownReady,
    OnIncomingMagicDamage,
    BeforeDamage,
    OnChannelComplete,
    OnMarkPulse,
    OnEffectPulse,
    OnEffectEnd,
    OnToggleOn,
    OnToggleOff,
    OnAreaStart,
    OnEmpoweredAttack,
    OnDodge,
    WhileIdle,
    OnCounterConsume,
    OnAreaResolved,
}

impl Trigger {
    pub const COUNT: usize = Trigger::OnAreaResolved as usize + 1;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Condition {
    ActiveEffect(String),
    InactiveEffect(String),
    HasMark(String),
    FromSpell(String),
    MovingTowardLowAlly {
        below: f64,
        radius: f64,
    },
    NearbyCast {
        radius: f64,
        champion_only: bool,
        includes_caster: bool,
        exclude: Vec<crate::parameters::Exclusion>,
    },
    Enemy,
    BasicAttack,
    BeforeOnHit,
    AfterDamage,
    CooldownReady,
    TargetAlive,
    AbilityActivation,
    ExactStacks(u16),
    KilledWith(crate::parameters::AttackSource),
    Exclude(Vec<crate::parameters::Exclusion>),
    CrossesHealthThreshold(f64),
    MinCount {
        counter: String,
        stacks: u16,
    },
    Hero,
    Minion,
    Monster,
    HealthLost,
    OwnerAlive,
    RecastWindowActive,
    CreditWithin {
        seconds_ref: String,
    },
    EndReasonIn(Vec<EndReason>),
    TargetKinds(Vec<crate::parameters::HitGroup>),
    AppliedControl {
        requires_knockup_applied: bool,
        delay_from_impact_ms: u32,
        cleanse_knockup_does_not_cancel: bool,
    },
    KillingSpell(String),
    CounterTiming {
        counts_blocked_attacks: bool,
        consume_damage: crate::parameters::AttackPhase,
        consume_heal: crate::parameters::AttackPhase,
    },
    PerPhase {
        phases: Vec<crate::parameters::HitPhase>,
        once_per_phase: bool,
        proc_target: crate::parameters::ProcTarget,
    },
    Counter(String),
    CounterReady(String),
    AttackNumber(u8),
    Select(crate::parameters::HitSelection),
    NearbyEnemyChampion,
    SpellLearned,
    UnmarkedAtHit(String),
    AttackPhase(crate::parameters::AttackPhase),
    InRiver,
    OutOfCombatWithChampions,
    InRange,
    MinChampionsHit(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    Recast,
    Expired,
    Dispelled,
    Consumed,
    Replaced,
    Death,
}
impl EndReason {
    pub(crate) fn valid_for(event: Trigger, reasons: &[Self]) -> bool {
        !reasons.is_empty()
            && reasons
                .iter()
                .enumerate()
                .all(|(i, r)| !reasons[..i].contains(r))
            && match event {
                Trigger::OnAreaEnd => reasons
                    .iter()
                    .all(|r| matches!(r, Self::Expired | Self::Recast)),
                Trigger::OnEffectEnd => true,
                _ => false,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InFlight {
    QueueUntilCreated,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lifetime {
    SourceArea,
    Impact,
    SourceDash,
    SourceMark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detection {
    #[default]
    Standard,
    TrueSight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occlusion {
    #[default]
    RadiusOnly,
    LineOfSight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DurationScope {
    RecastWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtendMode {
    AtLeast,
}

/// Existing non-generic action executors. Their event sources still have a
/// local key and a statically checked output contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NativeHandler {
    Hawk,
    Crystal,
    GuardBurst,
    Spin,
    ChargedDash,
    TargetDash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recast {
    pub window_ms: u32,
    pub period_ms: u32,
    pub initial_recasts: u8,
    pub max_recasts: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedTerm {
    OwnerMoveSpeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashSpeed {
    pub base: f64,
    pub add: Option<SpeedTerm>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchOrigin {
    OwnerAtLaunch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retry {
    EachTick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acquire {
    pub delay_ms: u32,
    pub fallback_ms: u32,
    pub recent_attack_ms: u32,
    pub retry: Retry,
    pub deadline_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MinionBonus {
    pub fraction: f64,
    pub multiplier: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CandidateSet {
    VisibleEnemies,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    CharmedByOwner,
    Hero,
    MinionBelowBaseHit,
    Other,
    RecentAttack,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TieBreak {
    Distance,
    SpawnSerial,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Allocation {
    FillInOrder,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionPlan {
    pub candidates: CandidateSet,
    pub priority: Vec<Priority>,
    pub base_hit_ref: String,
    pub tie_break: [TieBreak; 2],
    pub allocation: Allocation,
    pub radius: f64,
    #[serde(default)]
    pub priority_radius: Option<f64>,
    #[serde(default)]
    pub priority_groups: Vec<Priority>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterceptPass {
    #[default]
    Never,
    Outbound,
    Returning,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trajectory {
    #[default]
    Linear,
    Homing,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FlightMode {
    #[default]
    Direct,
    Ground,
    Fan,
    Return,
    ReturnShield,
    Piercing(Box<crate::parameters::Piercing>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Selection {
    #[default]
    Collision,
    Priority(Box<SelectionPlan>),
    MarkedFirst,
    CastTarget,
}

// A priority selection is an object in JSON. The binary pack keeps an
// explicit enum tag and never uses serde's untagged/deserialize_any path.
fn read_selection<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Selection, D::Error> {
    if !d.is_human_readable() {
        return Selection::deserialize(d);
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Name(String),
        Plan(Box<SelectionPlan>),
    }
    match Input::deserialize(d)? {
        Input::Plan(p) => Ok(Selection::Priority(p)),
        Input::Name(s) if s == "CastTarget" => Ok(Selection::CastTarget),
        Input::Name(s) if s == "Collision" => Ok(Selection::Collision),
        Input::Name(s) if s == "MarkedFirst" => Ok(Selection::MarkedFirst),
        _ => Err(serde::de::Error::custom("unknown projectile selection")),
    }
}
fn write_selection<S: serde::Serializer>(v: &Selection, s: S) -> Result<S::Ok, S::Error> {
    if s.is_human_readable()
        && let Selection::Priority(p) = v
    {
        return p.serialize(s);
    }
    v.serialize(s)
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileSpec {
    pub return_path: Option<crate::policies::ReturnPath>,
    pub owner_lockout: Option<crate::phases::Lockout>,
    #[serde(default)]
    pub interception: InterceptPass,
    pub range: Option<f64>,
    pub speed: Option<f64>,
    pub origin: Option<LaunchOrigin>,
    pub count: Option<u8>,
    pub max_per_target: Option<u8>,
    pub acquire: Option<Acquire>,
    pub repeat_multiplier: Option<f64>,
    pub minion_below_hp: Option<MinionBonus>,
    pub trajectory: Trajectory,
    #[serde(default)]
    pub mode: FlightMode,
    #[serde(
        default,
        deserialize_with = "read_selection",
        serialize_with = "write_selection"
    )]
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
    CastDirection,
    LastChampion,
    HitTarget,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Line,
    ConeUnion {
        count: u8,
        /// Deadlines are offsets from the triggering event, including the window end.
        #[serde(default)]
        first_pulse_ms: Option<u32>,
        interval_ms: u32,
        window_ms: u32,
        cone_radius: f64,
        cone_angle: f64,
        close_radius: f64,
        direction: crate::parameters::AimDirection,
    },

    Circle,
    Cone,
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recipient {
    #[serde(rename = "ref")]
    Ref(String),
    Owner,
    HitTarget,
    EnemyHero,
    AreaEnemies,
    Ground,
    AllyHero,
    AlliedHeroes,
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
    AddStack,
    Ignore,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectDefinition {
    pub adjustment: Option<crate::policies::Adjustment>,
    pub target_cap: Option<u8>,
    pub threshold: Option<u8>,
    pub apply_max_to: Option<String>,
    pub enables: Option<String>,
    pub key: String,
    pub from: Option<String>,
    pub area_query: Option<crate::parameters::AreaQuery>,
    #[serde(default)]
    pub inherit_duration: bool,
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
    pub first_pulse_ms: Option<u32>,
    #[serde(default)]
    pub stacking: Option<Stacking>,
    #[serde(default)]
    pub cooldown_ms: u32,
    #[serde(default)]
    pub radius: f64,
    pub basic_effects: Vec<BasicEffect>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum BasicEffect {
    RestartCooldown {
        starts_if_health_damage: bool,
    },
    Mark {
        name: String,
        #[serde(default)]
        mode: crate::policies::MarkMode,
        radius: Option<f64>,
        enables: Option<String>,
        end: Option<crate::policies::Bomb>,
    },
    ReduceDamage {
        damage_type: School,
        amount: Formula,
        max_damage_fraction: f64,
        pre_mitigation: bool,
    },
    CopyEffect {
        spell: String,
        effect: String,
        duration_ms: u32,
        eligible_from: String,
    },
    UpdateCounter(crate::parameters::CounterChange),
    Displace(crate::parameters::Displacement),
    Lockout(crate::phases::Lockout),
    RemoveShields {
        damage_mitigating_only: bool,
        before_damage: bool,
        ignores_spell_shield: bool,
    },
    SendProjectile(ProjectileSpec),
    CreateArea(AreaDefinition),
    EndArea {
        if_in_flight: InFlight,
    },
    NativeAction {
        handler: NativeHandler,
    },
    GrantRecast {
        amount: u8,
    },
    QueryArea {
        shape: Shape,
        travel: Option<crate::parameters::Travel>,
        #[serde(default)]
        delay_ms: u32,
        #[serde(default)]
        delay_from: DelayFrom,
    },
    Dash {
        permissions: Option<crate::parameters::DashPermissions>,
        range: Option<f64>,
        speed: Option<DashSpeed>,
        destination: Destination,
    },
    Blink {},
    EmpowerAttack {
        permissions: Option<crate::parameters::AttackPermissions>,
        reset_attack: bool,
        #[serde(default)]
        cone: bool,
    },
    // Additional operations used by equipment. Cooldowns and pulse clocks
    // belong to the binding, while each operation owns its actual coefficients.
    ResourceRegen(crate::policies::Regeneration),
    PlaceWard(WardSpec),
    Bounce {
        unused_bonus: f64,
        delay_ms: u32,
    },
    BindCompanion {},
    CompanionProgress(CompanionProgress),
    CompanionStrike(CompanionStrike),
    CampReward(CampReward),
    SmiteUpgrade(SmiteUpgrade),
    Damage {
        policy: Option<Box<crate::parameters::DamagePolicy>>,
        damage_type: School,
        amount: Formula,
    },
    Heal {
        policy: Option<Box<crate::parameters::HealPolicy>>,
        #[serde(deserialize_with = "read_amount")]
        amount: Formula,
    },
    Shield {
        kind: ShieldKind,
        amount: Formula,
    },
    Vision {
        lifetime: Option<Lifetime>,
        radius: Option<f64>,
        #[serde(default)]
        detection: Detection,
        // Absence is legal for a unit. Explicit area options are not.
        occlusion: Option<Occlusion>,
    },
    CooldownRefund {
        exclude_spell: Option<String>,
        #[serde(default)]
        once_per_cast: bool,
        #[serde(default)]
        flat_ms: u32,
        #[serde(default)]
        fraction: f64,
    },
    ExtendDuration {
        #[serde(default)]
        by_cast_time: Vec<crate::parameters::EffectRef>,
        scope: Option<DurationScope>,
        mode: Option<ExtendMode>,
        #[serde(default)]
        ms: u32,
    },
    RestoreMana(crate::policies::Mana),
    Control {
        policy: Option<crate::parameters::ControlPolicy>,
        kind: ControlKind,
    },
    ModifyStat {
        scaling: Option<Box<crate::parameters::Scaling>>,
        stat: StatChange,
        values: Vec<f64>,
    },
    PreventDamage {
        source: crate::parameters::DamageSource,
        min_source_distance: f64,
        check_at_damage_time: bool,
        include_indirect_sources: bool,
    },
    RandomCatch {
        idle_ms: u32,
        average_interval_ms: u32,
        rare_probability: f64,
        rewards: crate::parameters::Rewards,
        ability_power_duration_ms: u32,
    },
    IssueAttackOrder {},
    Dodge {
        sources: Vec<crate::parameters::DodgeSource>,
    },
    EndEffect {
        enable_after_ms: u32,
        auto_at_expiration: bool,
        mana_cost: f64,
        manual_counts_as_ability_activation: bool,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControlKind {
    InterruptChannel,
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
    UncancellableWindup,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShieldKind {
    Overheal,
    All,
    Magic,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum StatChange {
    DamageMultiplier,
    DamagePerBonusHealth,
    CriticalSlowMultiplier,
    Size,
    Armor,
    AttackSpeedReduction,
    MagicDamageReduction,
    LifeSteal,
    BonusHealth,
    FlatArmor,
    FlatMagicResistance,
    AttackRange,
    RangeBonus,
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
    CastRange,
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
    pub armor: f64,
    pub bonus_mr: f64,
    pub max_mana: f64,
    pub pre_mitigation_magic: f64,
    pub minion: bool,
    pub counter: u32,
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formula {
    pub curve: Option<crate::policies::Curve>,
    pub reference: Option<String>,
    #[serde(default)]
    pub armor: f64,
    #[serde(default)]
    pub bonus_mr: f64,
    #[serde(default)]
    pub max_mana: f64,
    #[serde(default)]
    pub pre_mitigation_magic: f64,
    #[serde(default)]
    pub target_max_hp_ap: f64,
    pub minion_multiplier: Option<f64>,
    pub counter: Option<String>,
    #[serde(default)]
    pub flat_per_stack: f64,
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
            && self.armor == 0.
            && self.max_mana == 0.
            && self.bonus_mr == 0.
            && self.pre_mitigation_magic == 0.
            && self.target_max_hp_ap == 0.
            && self.minion_multiplier.is_none()
            && self.counter.is_none()
            && self.flat_per_stack == 0.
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
        if self.curve.is_some() || self.reference.is_some() {
            return false;
        }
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
                self.armor,
                self.max_mana,
                self.bonus_mr,
                self.pre_mitigation_magic,
                self.target_max_hp_ap,
                self.flat_per_stack,
            ]
            .into_iter()
            .all(|n| n.is_finite() && n >= 0.)
            && self
                .minion_multiplier
                .is_none_or(|n| n.is_finite() && n >= 0.)
            && (self.flat_per_stack > 0.) == self.counter.is_some()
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
                || self.bonus_hp > 0.
                || self.armor > 0.
                || self.max_mana > 0.
                || self.bonus_mr > 0.
                || self.pre_mitigation_magic > 0.
                || self.target_max_hp_ap > 0.)
    }
    pub fn eval(&self, ctx: Inputs) -> f64 {
        let mut result = value(&self.by_rank, ctx.rank)
            + value(&self.by_level, ctx.level)
            + self.attack_ratio(ctx.rank) * ctx.ad
            + self.base_ad * ctx.base_ad
            + self.bonus_armor * ctx.bonus_armor
            + self.armor * ctx.armor
            + self.bonus_mr * ctx.bonus_mr
            + self.max_mana * ctx.max_mana
            + self.flat_per_stack * f64::from(ctx.counter)
            + self.pre_mitigation_magic * ctx.pre_mitigation_magic
            + self.bonus_ad * ctx.bonus_ad
            + (self.ap + value(&self.ap_by_rank, ctx.rank)) * ctx.ap
            + (self.target_max_hp
                + value(&self.max_hp_by_rank, ctx.rank)
                + self.hp_per_bonus_ad * ctx.bonus_ad
                + self.target_max_hp_ap * ctx.ap)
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
        if ctx.minion {
            result *= self.minion_multiplier.unwrap_or(1.)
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaDefinition {
    #[serde(default)]
    pub anchor: AreaAnchor,
    #[serde(default)]
    pub lifetime: AreaLifetime,
    #[serde(default)]
    pub radius_per_bonus_size_percent: f64,
    #[serde(default)]
    pub delay_ms: u32,
    pub shape: Shape,
    pub radius: f64,
    #[serde(default)]
    pub duration_ms: u32,
    #[serde(default)]
    pub interval_ms: u32,
    #[serde(default)]
    pub first_pulse_ms: Option<u32>,
    /// Optional bound on scheduled pulses. Does not shorten the area itself.
    #[serde(default)]
    pub max_pulses: Option<u32>,
    pub overlap: Overlap,
}
pub(crate) const MAX_MS: u32 = 14_400_000;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AreaAnchor {
    #[default]
    Fixed,
    FollowOwner,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AreaLifetime {
    #[default]
    Duration,
    WhileSourceActive,
}
impl AreaDefinition {
    pub fn follows(&self) -> bool {
        self.anchor == AreaAnchor::FollowOwner
    }
    pub fn life_ms(&self, spell: &crate::catalog::Ability) -> u32 {
        if self.lifetime == AreaLifetime::WhileSourceActive {
            MAX_MS
        } else if self.duration_ms != 0 {
            self.duration_ms
        } else {
            spell.duration_ms
        }
    }
    pub(crate) fn pulses(
        &self,
        start: u32,
        spell: &crate::catalog::Ability,
    ) -> Option<crate::clock::PulseSchedule> {
        if self.interval_ms == 0 {
            return None;
        }
        let first = self.first_pulse_ms.unwrap_or(self.interval_ms);
        let life = self.life_ms(spell);
        let end = self.max_pulses.map_or(life, |count| {
            let span = self.interval_ms.saturating_mul(count.saturating_sub(1));
            life.min(first.saturating_add(span))
        });
        Some(crate::clock::PulseSchedule::from_ms(
            start,
            first,
            self.interval_ms,
            end,
        ))
    }

    pub fn valid(&self, pulse: bool) -> bool {
        self.radius.is_finite()
            && self.radius > 0.
            && (1..=MAX_MS).contains(&self.duration_ms)
            && if pulse {
                (TICK_MS..=MAX_MS).contains(&self.interval_ms)
                    && self.first_pulse_ms.unwrap_or(self.interval_ms) <= self.duration_ms
                    && self.max_pulses != Some(0)
            } else {
                self.interval_ms == 0
                    && self.first_pulse_ms.unwrap_or(0) == 0
                    && self.max_pulses.is_none()
                    && self.overlap == Overlap::Independent
            }
    }
}

impl EffectDefinition {
    /// An omitted offset waits one interval. Zero remains an explicit value.
    pub fn first_pulse_ms(&self) -> u32 {
        self.first_pulse_ms.unwrap_or(self.interval_ms)
    }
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
    // A counter can be consumed immediately before a heal or damage op.
    // Keep the declared order; scalar accessors read the actual payload.
    fn payload(&self) -> &BasicEffect {
        match self.basic_effects.as_slice() {
            [BasicEffect::UpdateCounter(_), effect, ..] => effect,
            [first, ..] => first,
            [] => unreachable!("validated binding"),
        }
    }
    pub fn damage_school(&self) -> School {
        match self.payload() {
            BasicEffect::Damage { damage_type, .. } => *damage_type,
            _ => unreachable!("validated damage"),
        }
    }
    pub fn limit(&self) -> u8 {
        self.stacking.expect("validated stacking").max
    }
    pub fn amount(&self) -> &Formula {
        match self.payload() {
            BasicEffect::Damage { amount, .. }
            | BasicEffect::Heal { amount, .. }
            | BasicEffect::Shield { amount, .. } => amount,
            _ => unreachable!("validated formula"),
        }
    }
    /// Sparse champion-level tables select a tier, independently of spell rank.
    pub fn damage(&self, mut ctx: Inputs) -> f64 {
        let levels = match self.payload() {
            BasicEffect::Damage {
                policy: Some(p), ..
            } => &p.levels,
            BasicEffect::Heal {
                policy: Some(p), ..
            } => {
                if self.target == Recipient::Owner {
                    ctx.max_hp = ctx.owner_max_hp;
                }
                &p.levels
            }
            _ => return self.amount().eval(ctx),
        };
        if !levels.is_empty() {
            ctx.rank = levels.partition_point(|&level| level <= ctx.level).max(1) as u8;
        }
        let mut value = self.amount().eval(ctx);
        if let BasicEffect::Damage {
            policy: Some(p), ..
        } = self.payload()
        {
            if let Some(ratio) = p.target_max_hp_per_stack {
                value += ctx.max_hp * f64::from(ctx.counter) * ratio;
            }
            if let Some(ratio) = p.target_current_hp {
                value += (ctx.max_hp - ctx.missing_hp).max(0.) * ratio;
            }
            if let Some((per_stack, cap)) = p.multiplier_per_stack.zip(p.max_multiplier) {
                value *= (1. + per_stack * f64::from(ctx.counter)).min(cap);
            }
            if ctx.minion && !p.minion_multiplier_by_level.is_empty() {
                value *= self::value(&p.minion_multiplier_by_level, ctx.level);
            }
            if let Some(caps) = &p.damage_cap_by_target_kind {
                if ctx.monster {
                    value = value.min(caps.monster)
                }
                if ctx.minion {
                    value = value.min(caps.minion)
                }
            }
        }
        value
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
                BasicEffect::ModifyStat {
                    stat: k, values, ..
                } if *k == stat => Some(value(values, index)),
                _ => None,
            })
            .expect("validated stat")
    }
    pub fn heal(&self) -> f64 {
        self.amount().eval(Inputs::default())
    }
    pub fn radius(&self) -> f64 {
        match self.basic_effects[0] {
            BasicEffect::Vision {
                radius: Some(radius),
                ..
            }
            | BasicEffect::Mark {
                radius: Some(radius),
                ..
            } => radius,
            _ => unreachable!("validated radius"),
        }
    }
    pub fn slow_multiplier(&self) -> f64 {
        self.stat(1)
    }
    pub fn distance_stun(&self, distance: f64) -> u32 {
        let BasicEffect::Control {
            policy: Some(policy),
            ..
        } = &self.basic_effects[0]
        else {
            unreachable!("distance stun")
        };
        let crate::policies::Distance {
            min_ms,
            ms_per_unit,
        } = policy.distance.expect("distance stun");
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
            | BasicEffect::RestoreMana(crate::policies::Mana::PaidFraction { fraction }) => {
                fraction
            }
            _ => unreachable!("validated refund"),
        }
    }
    pub fn extension(&self) -> u32 {
        self.basic_effects
            .iter()
            .find_map(|op| match op {
                BasicEffect::ExtendDuration { ms: amount, .. } => Some(ms(*amount)),
                _ => None,
            })
            .expect("validated extension")
    }
    pub fn threshold(&self) -> u8 {
        self.threshold
            .or(self.target_cap)
            .expect("validated threshold")
    }
    pub fn gained_resists(&self) -> (u16, f64) {
        let BasicEffect::UpdateCounter(c) = &self.basic_effects[0] else {
            unreachable!("resist counter")
        };
        (c.max.unwrap(), self.modifier(StatChange::FlatArmor, 1))
    }

    pub(crate) fn valid_header(&self, ranks: usize) -> bool {
        self.valid_header_with_parent(ranks, 0)
    }

    pub(crate) fn valid_header_with_parent(&self, ranks: usize, parent_ms: u32) -> bool {
        self.valid_selector() && self.valid_timing(ranks, parent_ms)
    }

    pub(crate) fn valid_timing(&self, ranks: usize, parent_ms: u32) -> bool {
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
        if self.inherit_duration
            && (self.timing != Duration
                || ranked
                || self.duration_ms != 0
                || !(1..=MAX_MS).contains(&parent_ms))
        {
            return false;
        }
        let lifetime = self.inherit_duration || ranked || (1..=MAX_MS).contains(&self.duration_ms);
        let timed = match self.timing {
            Once => self.duration_ms == 0 && self.stacking.is_none(),
            Duration => lifetime && self.stacking.is_some(),
            Periodic => {
                lifetime
                    && self.stacking.is_some()
                    && (TICK_MS..=MAX_MS).contains(&self.interval_ms)
                    && self.first_pulse_ms() >= TICK_MS
                    && self.first_pulse_ms() <= self.duration_ms
            }
        };
        if self.key.is_empty()
            || !self
                .key
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            || !timed
            || self.timing != Periodic && (self.interval_ms != 0 || self.first_pulse_ms() != 0)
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
            self.triggers[0],
            self.target.clone(),
            self.timing,
            self.stacking,
            self.basic_effects.as_slice(),
        ) {
            (
                OnUse,
                Owner,
                Periodic,
                Some(p),
                [
                    Heal {
                        amount,
                        policy: None,
                    },
                ],
            ) => {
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
                        scaling: None,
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
                        policy: None,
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
