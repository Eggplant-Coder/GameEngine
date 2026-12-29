//! Typed operands and policies. None of these values dispatch work on their own.
use crate::parameters::{CompareWith, End};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub enum Mana {
    Flat {
        amount: f64,
        refund_cost: bool,
    },
    PaidFraction {
        fraction: f64,
    },
    Missing {
        missing_mana_by_rank: Vec<f64>,
        vs_champion_multiplier: f64,
    },
    Level {
        by_level: Vec<f64>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HealthCost {
    pub max_hp: f64,
    pub reduction_if_effect: String,
    pub reduction_by_rank: Vec<f64>,
    pub minimum_cast_health_fraction: f64,
    pub minimum_remaining_health: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StackCost {
    pub counter: String,
    pub cost_by_stack: Vec<f64>,
    pub replaces_base_cost: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CooldownScale {
    pub stack_step: u16,
    pub multiplier_per_step: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    pub damage_ref: String,
    pub compares: CompareWith,
    pub ignores_shields_and_invulnerability: bool,
    pub indicator_only: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ramp {
    pub ramp_ms: u32,
    pub min: f64,
    pub max: f64,
    pub affects: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bomb {
    pub at_expiration: bool,
    pub at_stacks: u16,
    pub delay_for_spell: String,
    pub delay_until: End,
    pub expiration_still_detonates: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReturnPath {
    pub effect: String,
    pub once_per_cast: bool,
    pub interceptable: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Distance {
    pub min_ms: u32,
    pub ms_per_unit: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpeedTransfer {
    pub source_effect: String,
    pub use_raw_speed_lost: bool,
    pub snapshot_on_hit: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub enum MarkMode {
    #[default]
    Apply,
    Refresh,
    Upsert,
    Exclusive,
    Preserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Adjustment {
    Ranged { ratio: f64 },
    Minion { ratio: f64 },
    DurationRanged { ms: u32 },
    CombatGrace { ms: u32 },
    Rearm { ms: u32, initial_ms: u32 },
    CrossesHealth { fraction: f64 },
    Consumption { once: bool },
    MonsterCombat { outgoing: f64, incoming: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Regeneration {
    Health {
        hp5: f64,
        interval_ms: u32,
        melee: f64,
        ranged: f64,
    },
    Mana {
        mana: f64,
        in_combat: f64,
        no_mana_ratio: f64,
        interval_ms: u32,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Curve {
    Level {
        low: f64,
        high: f64,
        from_level: u8,
        to_level: u8,
        #[serde(default)]
        missing_hp_multiplier: f64,
    },
    CurrentHealth {
        melee: f64,
        ranged: f64,
        non_hero_cap: f64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactCharge {
    pub magic: u8,
    pub control: u8,
    pub magic_lockout_ms: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CounterPulse {
    pub amount: u8,
    pub limit: u8,
    pub interval_ms: u32,
}
