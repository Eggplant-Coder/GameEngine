//! Structured parameters for reusable V3 effects. The reserve catalog is
//! type-checked separately. The live catalog admits only parameters consumed
//! by its bound handlers.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaQuery {
    pub center: Center,
    pub radius: Option<f64>,
    pub include_primary: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Center {
    #[serde(rename = "KilledTarget")]
    Killed,
    #[serde(rename = "PrimaryTarget")]
    Primary,
    #[serde(rename = "MarkedTarget")]
    Marked,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Move,
    Cast,
    Attack,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    #[serde(rename = "ProjectileEnds")]
    Projectile,
    #[serde(rename = "PullEnds")]
    Pull,
    #[serde(rename = "KnockbackEnds")]
    Knockback,
    #[serde(rename = "CastEnds")]
    Cast,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    ParallelToPrimary,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Impact,
    CasterAtRelease,
    CastStart,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Movement {
    KnockBack,
    Pull,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleSource {
    TotalArmor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleMode {
    PercentIncrease,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactRequirement {
    KnockUpApplied,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackSource {
    BasicAttack,
    EmpoweredBasicAttack,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Distribution {
    PerTickWeights,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interpolation {
    Linear,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Exclusion {
    Structure,
    Monster,
    Ward,
    JunglePlant,
    NonTurretStructure,
    SecondaryDamage,
    Untargetable,
    Toggle,
    Hero,
    Transformation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashPermissions {
    #[serde(default)]
    pub allowed_spells: Vec<String>,
    pub range_override: Option<RangeOverride>,
    #[serde(default)]
    pub allow_spell_casts: bool,
    #[serde(default)]
    pub stop_on_enemy_collision: bool,
    #[serde(default)]
    pub displacement_immune: bool,
    #[serde(default)]
    pub distance_dependent: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackPermissions {
    pub uncancellable_windup: Option<bool>,
    pub activation: Option<AttackPhase>,
    pub charges: Option<u8>,
    pub refresh_on_attack: Option<bool>,
    pub exclude_target_kind: Option<Exclusion>,
    #[serde(default)]
    pub eligible_sources: Vec<String>,
    pub bonus_range: Option<f64>,
    pub consume_only_if: Option<ContactRequirement>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Travel {
    pub distance_points: [f64; 2],
    pub delay_ms: [u32; 2],
    pub interpolation: Interpolation,
    pub clamp: bool,
}
impl Travel {
    pub fn delay(&self, distance: f64) -> f64 {
        let [a, b] = self.distance_points;
        let t = ((distance - a) / (b - a)).clamp(0., 1.);
        let [start, end] = self.delay_ms.map(f64::from);
        start + t * (end - start)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraPerStack {
    pub counter: String,
    pub by_rank: Vec<f64>,
    pub ap: f64,
    pub max_mana: f64,
    pub use_precast_stacks: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamagePolicy {
    #[serde(default)]
    pub levels: Vec<u8>,
    pub counter: Option<String>,
    pub target_max_hp_per_stack: Option<f64>,
    pub target_current_hp: Option<f64>,
    pub max_multiplier: Option<f64>,
    pub separate_damage_instance: Option<bool>,
    pub separate_damage_per_slash: Option<bool>,
    pub spell_shield_blocks: Option<bool>,
    pub life_steal_effectiveness: Option<f64>,
    #[serde(default)]
    pub minion_multiplier_by_level: Vec<f64>,
    #[serde(default)]
    pub life_steal_sources: Vec<AttackSource>,
    #[serde(default)]
    pub spell_shield_blocks_sources: Vec<String>,
    pub damage_cap_by_target_kind: Option<TargetCaps>,
    pub crit_applies_to_base_only: Option<bool>,
    pub cap_per_second: Option<f64>,
    pub structure_multiplier: Option<f64>,
    pub monster_hp_component_cap: Option<f64>,
    pub bonus_per_stack: Option<ExtraPerStack>,
    pub multiplier_per_stack: Option<f64>,
    pub max_stacks: Option<u8>,
    pub crit_chance_multiplier_ratio: Option<f64>,
    pub infinity_edge_crit_chance_multiplier_ratio: Option<f64>,
    pub center: Option<Center>,
    pub radius: Option<f64>,
    pub turret_radius: Option<f64>,
    pub can_crit: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealPolicy {
    #[serde(default)]
    pub levels: Vec<u8>,
    pub distribution: Option<Distribution>,
    pub tick_count: Option<u8>,
    #[serde(default)]
    pub weights_by_tick_group: Vec<f64>,
    pub ticks_per_group: Option<u8>,
    pub weights_approximate: Option<bool>,
    pub low_health_threshold: Option<f64>,
    pub low_health_multiplier: Option<f64>,
    pub includes_caster: Option<bool>,
    pub global: Option<bool>,
    pub includes_untargetable: Option<bool>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlPolicy {
    pub distance: Option<crate::policies::Distance>,
    pub requires_displacement: Option<bool>,
    pub dispellable: Option<bool>,
    pub spell_shield_blocks: Option<bool>,
    pub ends_when_forced_movement_stops: Option<bool>,
    pub until: Option<End>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scaling {
    pub interval_ms: Option<u32>,
    pub stack_limit: Option<u8>,
    pub transfer: Option<crate::policies::SpeedTransfer>,
    pub spell_shield_blocks: Option<bool>,
    pub spell: Option<String>,
    pub per_stack: Option<String>,
    pub duration_ms_per_ap: Option<f64>,
    pub non_buff_bonus_attack_speed_ratio: Option<f64>,
    pub source: Option<DamageSource>,
    pub bonus_ad: Option<f64>,
    pub per_additional_champion_bonus_ad: Option<f64>,
    #[serde(default)]
    pub per_additional_champion_by_rank: Vec<f64>,
    pub source_stat: Option<ScaleSource>,
    pub divisor: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub exclude: Vec<String>,
    pub operation: Option<ScaleMode>,
    pub when_shielded_multiplier: Option<f64>,
    pub shield: Option<String>,
    pub decays_over_duration: Option<bool>,
    #[serde(default)]
    pub levels: Vec<u8>,
    #[serde(default)]
    pub ramp_per_second_by_rank: Vec<f64>,
    #[serde(default)]
    pub max_by_rank: Vec<f64>,
    pub max_at_modified_duration_end: Option<bool>,
    pub blocked_by_slow_immunity: Option<bool>,
    pub refresh_while_in_area: Option<bool>,
    pub ap_ratio: Option<f64>,
    #[serde(default)]
    pub applies_to: Vec<String>,
    pub snapshot_rank: Option<bool>,
    pub linear_decay_ms: Option<u32>,
    pub decay_to: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Displacement {
    pub kind: Movement,
    pub distance: Option<f64>,
    pub max_distance: Option<f64>,
    #[serde(default)]
    pub distance_by_rank: Vec<f64>,
    pub speed: Option<f64>,
    pub origin: Option<Anchor>,
    pub secondary_direction: Option<Direction>,
    pub through_terrain: Option<bool>,
    pub offset_in_front_of_caster: Option<f64>,
    pub caster_position_at: Option<Anchor>,
    pub max_airborne_ms: Option<u32>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CounterChange {
    pub contact: Option<crate::policies::ContactCharge>,
    pub pulse: Option<crate::policies::CounterPulse>,
    pub max: Option<u16>,
    pub limited_source_cap: Option<u16>,
    #[serde(default)]
    pub limited_sources: Vec<StackSource>,
    pub excludes_additional_voidgrubs_from_same_spawn: Option<bool>,
    pub reset_on_death: Option<bool>,
    pub decay_one_every_ms: Option<u32>,
    pub scope: Option<CounterScope>,
    pub source: Option<AttackSource>,
    pub consume_on_next_hit_at_stacks: Option<u16>,
    pub consume_on_next_hit_under_buff: Option<BuffThreshold>,
    pub no_proc_damage_or_consumption_on_ward: Option<bool>,
    pub name: String,
    pub add: Option<u16>,
    pub hero_large_minion_or_large_monster_add: Option<u16>,
    pub permanent: Option<bool>,
    pub after_damage: Option<bool>,
    pub refresh_bomb_timer: Option<bool>,
    pub source_owner_only: Option<bool>,
    pub accumulate: Option<bool>,
    pub consume: Option<u16>,
}

// Additional authored policies. These are opt-in for draft graphs only;
// registering executable skills also requires the live spell contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackSource {
    Minion,
    NonEpicMonster,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterScope {
    Owner,
    Cast,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackPhase {
    OnAttack,
    OnHit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitGroup {
    Hero,
    RiftScuttler,
    LargeMonster,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitSelection {
    FarthestThrustHit,
    PrimaryIfChampionElseFarthestChampion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitPhase {
    FirstSlash,
    Thrust,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcTarget {
    ClosestHitTarget,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageSource {
    ChampionAreaAbility,
    EnemyChampion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DodgeSource {
    NonTurretBasicAttack,
    EligibleOnHitAbility,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AimDirection {
    OriginalCastDirection,
    AttackTargetAtAttackCompletion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareWith {
    CurrentHealth,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeOverride {
    pub required_mark: String,
    pub range: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuffThreshold {
    pub effect: String,
    pub threshold: u16,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectRef {
    pub slot: String,
    pub key: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
pub struct TargetCaps {
    pub minion: f64,
    pub monster: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidthSample {
    pub bonus_size: f64,
    pub tolerance: Option<f64>,
    pub width: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piercing {
    pub direction: AimDirection,
    pub origin_offset: Option<f64>,
    pub width: Option<f64>,
    pub close_radius: Option<f64>,
    #[serde(default)]
    pub width_by_bonus_size: Vec<WidthSample>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatchReward {
    pub gold: u32,
    pub ability_power: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rewards {
    pub normal: CatchReward,
    pub rare: CatchReward,
}
