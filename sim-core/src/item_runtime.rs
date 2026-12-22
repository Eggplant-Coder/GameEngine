//! Read-only, validated item rules. Dispatch uses the trigger and recipient;
//! keys are presentation names only. No strings are parsed during a hit.
use crate::{
    catalog::{BLACK_CLEAVER, Item, JungleRules},
    clock::ms,
    definitions::{
        self, BasicEffect as Op, CampReward, CompanionProgress, EffectDefinition as Effect,
        Recipient, Trigger, WardSpec,
    },
};
use Trigger::*;

pub(crate) fn scaled(level: u8, from: u8, to: u8, low: f64, high: f64) -> f64 {
    low + (high - low) * f64::from(level.clamp(from, to) - from) / f64::from(to - from)
}

impl Item {
    pub(crate) fn effect_for(&self, event: Trigger, target: Recipient) -> &Effect {
        self.effects
            .iter()
            .find(|e| e.trigger == event && e.target == target)
            .expect("validated item binding")
    }
    pub(crate) fn ward_spec(&self) -> &WardSpec {
        let Op::PlaceWard(spec) = &self.effect(OnUse).basic_effects[0] else {
            unreachable!("ward")
        };
        spec
    }
}
impl JungleRules {
    pub(crate) fn companion(&self, event: Trigger) -> &Effect {
        definitions::binding(&self.companion_effects, event)
    }
    pub(crate) fn progress_rule(&self) -> &CompanionProgress {
        let Op::CompanionProgress(value) = &self.companion(OnPurchase).basic_effects[0] else {
            unreachable!("companion progress")
        };
        value
    }
    pub(crate) fn reward(&self) -> &CampReward {
        let Op::CampReward(value) = &self.companion(OnCampKill).basic_effects[0] else {
            unreachable!("camp reward")
        };
        value
    }
    pub(crate) fn hunt(&self) -> (f64, f64) {
        let Op::Hunt { outgoing, incoming } = self.companion(OnMonsterHit).basic_effects[0] else {
            unreachable!("hunt")
        };
        (outgoing, incoming)
    }
}

impl Effect {
    pub(crate) fn recharge(&self) -> (u8, u8, u32) {
        let Op::Recharge {
            amount,
            limit,
            interval_ms,
        } = self.basic_effects[0]
        else {
            unreachable!("recharge")
        };
        (amount, limit, interval_ms)
    }
    pub(crate) fn cooldown(&self) -> u32 {
        ms(self.cooldown_ms)
    }
    pub(crate) fn clocks(&self) -> [u32; 3] {
        [self.first_pulse_ms, self.interval_ms, self.duration_ms]
    }
    pub(crate) fn level_shield(&self, level: u8) -> f64 {
        match self.basic_effects[0] {
            Op::LevelShield {
                low,
                high,
                from_level,
                to_level,
            } => scaled(level, from_level, to_level, low, high),
            Op::Overheal {
                overheal_low,
                overheal_high,
                from_level,
                to_level,
            } => scaled(level, from_level, to_level, overheal_low, overheal_high),
            _ => unreachable!("level shield"),
        }
    }
    pub(crate) fn ranged_scale(&self, ranged: bool) -> f64 {
        let Op::RangedScale { ratio } = self.basic_effects[1] else {
            unreachable!("ranged scale")
        };
        if ranged { ratio } else { 1. }
    }
    pub(crate) fn ramp(&self, elapsed_ms: u32) -> f64 {
        let Op::DamageRamp {
            power,
            interval_ms,
            max_stacks,
        } = self.basic_effects[0]
        else {
            unreachable!("damage ramp")
        };
        power * f64::from((elapsed_ms / interval_ms).min(u32::from(max_stacks)))
    }
}

// Select one effect for each non-stacking family. Inventory order must not
// decide which item wins after an upgrade or when two components coexist.
pub(crate) fn spellblade(held: &[u16; 6]) -> Option<u16> {
    [3078, 3057].into_iter().find(|id| held.contains(id))
}
pub(crate) fn rage(held: &[u16; 6], on_hit: bool, physical: bool) -> Option<(u16, Trigger)> {
    if on_hit && held.contains(&3078) {
        Some((3078, OnHit))
    } else if on_hit && held.contains(&3044) {
        Some((3044, OnHit))
    } else if physical && held.contains(&BLACK_CLEAVER) {
        Some((BLACK_CLEAVER, OnPhysicalDamage))
    } else {
        None
    }
}
pub(crate) fn burn(held: &[u16; 6]) -> Option<u16> {
    [6653, 2508].into_iter().find(|id| held.contains(id))
}
pub(crate) fn ramp(held: &[u16; 6]) -> Option<u16> {
    [6653, 3147].into_iter().find(|id| held.contains(id))
}
pub(crate) fn thorns(held: &[u16; 6]) -> Option<u16> {
    [3075, 3076].into_iter().find(|id| held.contains(id))
}
