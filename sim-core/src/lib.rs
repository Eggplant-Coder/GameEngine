#![forbid(unsafe_code)]
mod clock;
mod cooldown;
pub use clock::{DT, HOUR_TICKS, MAX_WORLD_TICKS, TICK_MS, at, elapsed_ms, ms, sec, seconds};
pub(crate) use clock::{PulseSchedule, due, due_from, millis};
mod abilities;
mod api;
mod arena;
#[cfg(test)]
mod fog_tests;
mod forts;
mod lane_effects;
mod lanes;
#[cfg(test)]
mod objectives;
#[cfg(test)]
mod observation_tests;
pub use lanes::Summary;
mod actions;
mod bindings;
#[cfg(test)]
mod candidate;
mod catalog;
#[cfg(test)]
mod champion_catalog_test;
mod contact_rules;
mod definitions;
mod dispatch;
pub use dispatch::BudgetFailure;
mod graph;
pub mod intercept;
mod item_contracts;
mod item_runtime;
mod modifiers;
mod spell_contracts;
pub use catalog::{
    ItemDefinition, OtherResource, SpellDefinition, TargetFilter, TargetTeam, TargetType,
};
pub use definitions::{
    AreaDefinition, BasicEffect, Condition, DelayFrom, Destination, EffectDefinition, FlightMode,
    Formula, ProjectileSpec, Selection, Shape, Timing, Trajectory, Trigger,
};
pub(crate) use definitions::{ControlKind, Inputs, Overlap, StatChange};
mod collision;
mod combat;
mod commands;
mod composition;
mod darius;
#[cfg(test)]
mod duels;
mod economy;
mod effects;
use effects::{SlowCurve, Status};
mod equipment;
#[cfg(test)]
mod equipment_test;
mod grid;
mod hit_history;
mod host;
#[cfg(test)]
mod interaction_tests;
mod invariants;
mod jungle;
#[cfg(test)]
mod jungle_tests;
mod ldb;
mod sight;
mod souls;
mod spell_effects;
mod spell_timers;
mod spellbook;
mod timelines;
mod travel;
mod trinkets;
pub use catalog::MonsterKind;
mod metrics;
mod mobility;
pub use metrics::Usage;
mod fields;
mod movement;
mod navigation;
mod parameters;
mod periodic;
mod phase_runtime;
mod phases;
mod policies;
mod reactions;
#[cfg(test)]
mod reserve;
mod summons;
pub use navigation::{Rift, rift};
pub use summons::PetKind;
mod projectiles;
mod proof;
mod public;
pub use proof::{TraceDigest, TraceLog};
pub use public::{DeathCredit, FEED_CAPACITY, HeroHistory, KillNotice, RememberedCast, ScoreLine};
mod replay;
mod replay_digest;
pub mod version {
    include!(concat!(env!("OUT_DIR"), "/version.rs"));
    pub const FINGERPRINT: [u8; 32] =
        *include_bytes!(concat!(env!("OUT_DIR"), "/rules.fingerprint"));
    pub const REPLAY: u32 = 3;
    pub const DIGEST: u32 = 2;
    pub const SNAPSHOT: &[u8; 4] = b"LS14";
    pub const BINARY: &[u8; 4] = b"LRP3";
}
pub mod resolution;
#[cfg(test)]
impl Config {
    fn combat_fixture(seed: u64) -> Config {
        use Champion::*;
        Config {
            roster: [
                Ashe, Garen, MasterYi, Ahri, Leona, Ezreal, Darius, Vi, Lux, Morgana,
            ],
            ..Config::fixture(seed)
        }
    }
    fn combat_rift(seed: u64) -> Config {
        Config {
            map: MapKind::Rift,
            ..Config::combat_fixture(seed)
        }
    }
}

mod roster;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Top,
    Jungle,
    Mid,
    Bot,
    Support,
}
pub fn seat_role(seat: usize) -> Role {
    const ROLES: [Role; TEAM_SIZE] = include!(concat!(env!("OUT_DIR"), "/seat_roles.rs"));
    ROLES[seat % TEAM_SIZE]
}

pub use roster::{Champion, DEFAULT_ROSTER, Roster, SEATS, TEAM_SIZE};
mod rules;
mod scenes;
mod scheduled;
mod settle;
#[cfg(test)]
mod spells_test;
mod state;
#[cfg(test)]
mod stress;
mod types;
mod vi;
mod world;
mod yi;
pub use api::Session;
pub use arena::Pool;
pub use catalog::{
    Ability, Aim, AmmoDefinition, Applies, Catalog, ChampionDef, General, Item, Kit, School,
};
pub use combat::{AttackTag, DamageType, contact};
pub use definitions::{Detection, Occlusion};
pub use grid::{Bounds, Grid};
pub use host::MatchHost;
pub use ldb::{ASHE_SAMPLE, ASHE_SOURCE, Ldb};
pub use phases::CooldownStartPolicy;
pub use replay::{Input, Recorded, Replay};
pub use rules::*;
pub use types::*;
pub use world::{MAX_FUTURE, World};
