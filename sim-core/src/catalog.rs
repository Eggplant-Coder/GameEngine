//! Shared schema used by the content compiler and by native/WASM loaders.

// Keep the header at 48 bytes. Starting at LDB10 the version lives in the
// existing u32 after the magic, without a second single-digit version.
pub(crate) const PACK_MAGIC: &[u8; 4] = b"LDB\0";
pub(crate) const PACK_VERSION: u32 = 17;

use crate::definitions::{self, EffectDefinition, Trigger};
#[derive(Debug, Serialize, Deserialize)]
pub struct LaneRules {
    pub push_start: f64,
    pub push_cap: f64,
    pub push_damage: f64,
    pub super_defense: f64,
    pub super_hp5: f64,
    pub super_hp5_step: f64,
    pub super_hp5_flat_through: u32,
    pub super_hp5_last_upgrade: u32,
    pub structure_attack_ap: f64,
    pub melee_turret_bonus: f64,
    pub help_range: f64,
    pub fountain_period: f64,
    pub fountain_range: f64,
    pub fountain_damage: f64,
    pub grace_duration: f64,
    pub grace_health: f64,
    pub grace_cap: f64,
    pub growth_first: f64,
    pub growth_hold: f64,
    pub growth_wait: f64,
    pub growth_ramp: f64,
    pub growth_min: [f64; 2],
    pub growth_max: [f64; 2],
    pub sources: BTreeMap<String, Source>,
    pub minions: [MinionDef; 4],
    pub forts: [FortDef; 6],
    pub turret_sight: f64,
    pub turret_range: f64,
    pub turret_radius: f64,
    pub turret_as: f64,
    pub turret_missile: f64,
    pub wave_gap: f64,
    pub first_wave: f64,
    pub upgrade: f64,
    pub shares: f64,
    pub attack_multiplier: f64,
    pub ward_sight: f64,
    pub assumptions: LaneEstimates,
    pub wave_intervals: [f64; 3],
    pub wave_change: [f64; 2],
    pub siege_every: f64,
    pub aggro_range: f64,
    pub assist_range: f64,
    pub xp_range: f64,
    pub speed: f64,
    pub speed_step: f64,
    pub speed_at: [f64; 4],
    pub reinforced_reduction: f64,
    pub reinforced_delay: f64,
    pub turret_pen: f64,
    pub plate_fractions: [f64; 5],
    pub plate_gold: f64,
    pub first_tower: f64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct MinionDef {
    pub hp: f64,
    pub ad: f64,
    pub attack_speed: f64,
    pub range: f64,
    pub armor: f64,
    pub mr: f64,
    pub radius: f64,
    pub path_radius: f64,
    pub gold: f64,
    pub xp: f64,
    pub tower_fraction: f64,
    pub pct_hit: f64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct FortDef {
    pub hp: f64,
    pub ad: f64,
    pub armor: f64,
    pub mr: f64,
    pub global_gold: f64,
    pub regen: f64,
    pub respawn: f64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct LaneEstimates {
    pub super_aura: f64,
    pub source: String,
    pub tower_windup: f64,
    pub melee_windup: f64,
    pub caster_windup: f64,
    pub siege_windup: f64,
    pub super_windup: f64,
    pub caster_missile: f64,
    pub siege_missile: f64,
    pub inhib_radius: f64,
    pub nexus_radius: f64,
    pub reinforced_radius: f64,
    pub shop_radius: f64,
}

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub page_id: u32,
    pub revision: u32,
    pub date: String,
    pub section: String,
    pub mode: String,
}
impl Source {
    pub fn verified(&self) -> bool {
        self.url
            .starts_with("https://wiki.leagueoflegends.com/en-us/")
            && self.page_id > 0
            && self.revision > 0
            && self.mode == "SR"
            && !self.section.is_empty()
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub champions: Vec<ChampionDef>,
    pub general: General,
    pub kits: Vec<Kit>,
    pub lane: LaneRules,
    pub jungle: JungleRules,
    pub objectives: ObjectiveRules,
    pub items: Vec<Item>,
}
// A pulse window can issue at most one hit per target per simulation tick.
// Reject sub-tick periods at the data boundary instead of silently losing hits.
pub(crate) fn valid_period(seconds: f64) -> bool {
    seconds.is_finite() && seconds >= crate::clock::DT
}
impl Catalog {
    pub fn valid(&self) -> bool {
        let mut keys = std::collections::BTreeSet::new();
        self.general.passive_every_ms >= crate::clock::TICK_MS
            && valid_period(self.objectives.void_tick)
            && (1..=crate::clock::elapsed_ms(crate::clock::MAX_WORLD_TICKS))
                .contains(&crate::clock::millis(self.objectives.elder_delay))
            && valid_period(self.lane.fountain_period)
            && valid_period(self.jungle.smite_recharge)
            && self.jungle.ward_recharge.into_iter().all(valid_period)
            && self.objectives.sources.values().all(Source::verified)
            && self.jungle.sources.values().all(Source::verified)
            && self.jungle.monsters.len() == MonsterKind::Baron as usize + 1
            && self.jungle.monsters.iter().enumerate().all(|(i, d)| {
                i == d.kind as usize
                    && self.jungle.sources.contains_key(&d.source)
                    && d.hp.iter().all(|&n| n > 0.)
                    && d.radius > 0.
                    && (1..=18).contains(&d.min_level)
            })
            && self.lane.sources.values().all(Source::verified)
            && self
                .lane
                .minions
                .iter()
                .all(|d| d.hp > 0. && d.attack_speed > 0. && d.radius > 0.)
            && self.lane.forts.iter().all(|d| d.hp > 0.)
            && valid_period(self.lane.upgrade)
            && self.lane.super_hp5_flat_through <= self.lane.super_hp5_last_upgrade
            && self.lane.super_hp5_flat_through > 0
            && [
                self.lane.super_hp5_step,
                self.lane.super_hp5,
                self.lane.structure_attack_ap,
                self.lane.melee_turret_bonus,
                self.lane.help_range,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x >= 0.)
            && self.lane.wave_change[0] < self.lane.wave_change[1]
            && self.lane.wave_change[0] > self.lane.first_wave
            && valid_period(self.lane.wave_gap)
            && self.lane.wave_intervals.iter().copied().all(valid_period)
            && self.kits.len() == crate::roster::Champion::COUNT
            && self.kits.iter().all(|k| {
                k.source.verified()
                    && crate::roster::Champion::from_key(&k.key).is_some()
                    && k.validate_attack_delivery(&self.champions).is_ok()
                    && (0..k.spells.len()).all(|slot| k.cooldown_target(slot).is_ok())
                    && k.spells.iter().enumerate().all(|(i, s)| s.valid(&k.key, i))
                    && k.spells.iter().all(|s| {
                        s.effects
                            .iter()
                            .flat_map(|d| &d.basic_effects)
                            .all(|op| match op {
                                definitions::BasicEffect::Dash {
                                    permissions: Some(p),
                                    ..
                                } => p.allowed_spells.iter().all(|name| {
                                    k.spells[1..]
                                        .iter()
                                        .filter(|a| a.name == *name && a.aim() != Aim::Passive)
                                        .count()
                                        == 1
                                }),
                                _ => true,
                            })
                    })
                    && (k.spells[4].recast.is_none()
                        || k.spells[0].collects_fragments()
                            && k.spells[0].stats.contains_key("window"))
            })
            && crate::item_contracts::valid(&self.items, &self.jungle.companion_effects)
            && self.items.iter().all(|i| {
                i.id != 0
                    && i.cost > 0.
                    && i.sell <= i.cost
                    && i.source.verified()
                    && i.recipe
                        .iter()
                        .all(|part| self.items.iter().any(|p| p.id == *part && p.cost < i.cost))
            })
            && self
                .items
                .iter()
                .map(|i| i.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.items.len()
            && self
                .kits
                .iter()
                .map(|k| k.key.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.kits.len()
            && self.general.sources.values().all(Source::verified)
            && self.champions.iter().all(|c| {
                c.source.verified()
                    && !c.key.is_empty()
                    && c.key
                        .bytes()
                        .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'_')
                    && keys.insert(c.key.as_str())
                    && c.range > 0.
                    && c.radius > 0.
                    && c.ms > 0.
                    && c.hp > 0.
                    && c.base_as > 0.
                    && c.range_up.is_finite()
                    && c.range_up >= 0.
                    && match c.missile {
                        Some(speed) => speed.is_finite() && speed >= 0.,
                        None => crate::roster::Champion::from_key(&c.key).is_none(),
                    }
                    && c.other_resource.as_ref().is_none_or(|r| {
                        c.mana == 0.
                            && c.mana_up == 0.
                            && c.mp5 == 0.
                            && c.mp5_up == 0.
                            && !r.kind.trim().is_empty()
                            && r.kind != "Mana"
                            && r.kind != "None"
                            && [r.base, r.growth, r.regen5, r.regen5_up]
                                .into_iter()
                                .all(|v| v.is_finite() && v >= 0.)
                    })
                    && (0.0..1.0).contains(&c.windup)
            })
            && crate::roster::Champion::ALL
                .iter()
                .all(|id| keys.contains(id.key()))
    }
}
/// Non-mana resource values from the PC data table. Retained for reference,
/// without enabling resource mechanics for an unregistered champion.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherResource {
    pub kind: String,
    pub base: f64,
    pub growth: f64,
    pub regen5: f64,
    pub regen5_up: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChampionDef {
    pub key: String,
    pub source: Source,
    pub hp: f64,
    pub hp_up: f64,
    pub mana: f64,
    pub mana_up: f64,
    pub hp5: f64,
    pub hp5_up: f64,
    pub mp5: f64,
    pub mp5_up: f64,
    pub armor: f64,
    pub armor_up: f64,
    pub mr: f64,
    pub mr_up: f64,
    pub ad: f64,
    pub ad_up: f64,
    pub ms: f64,
    pub range: f64,
    pub base_as: f64,
    pub as_ratio: f64,
    pub as_up: f64,
    pub windup: f64,
    pub windup_mod: f64,
    /// Some(0) has no missile. None is an unlisted or weapon-dependent speed.
    pub missile: Option<f64>,
    #[serde(default)]
    pub other_resource: Option<OtherResource>,
    #[serde(default)]
    pub range_up: f64,
    pub radius: f64,
    pub path_radius: f64,
    pub selection_radius: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct General {
    pub homeguard: TravelRules,
    pub sources: BTreeMap<String, Source>,
    pub gold: f64,
    pub passive_gold: f64,
    pub crit_damage: f64,
    pub passive_from_ms: u32,
    pub passive_every_ms: u32,
    pub recall_ms: u32,
    pub champ_sight: f64,
    pub minion_sight: f64,
    pub ward_sight: f64,
    pub xp_start: f64,
    pub xp_step: f64,
    pub growth_start: f64,
    pub growth_step: f64,
    pub death: [f64; 18],
    pub xp_solo: [f64; 18],
    pub xp_team: [f64; 18],
    pub bounty: [f64; 18],
    pub first_blood: f64,
    pub assist_frac: f64,
    pub kill_window_ms: u32,
    pub kill_xp_radius: f64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Kit {
    pub key: String,
    pub source: Source,
    pub spells: [Ability; 5],
}
#[derive(Debug, Serialize, Deserialize, Copy, Clone, PartialEq, Eq)]
pub enum Aim {
    Passive,
    SelfCast,
    Direction,
    Enemy,
    Ground,
    Ally,
    Any,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitGroup {
    Hero,
    Minion,
    Structure,
    Monster,
    Ward,
    Summon,
}

// Keep the wire order. Every new kind must declare its group here.
macro_rules! unit_kinds {
    ($($kind:ident => $group:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Kind { $($kind),+ }
        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Self::$kind),+];
            pub const fn group(self) -> UnitGroup {
                match self { $(Self::$kind => UnitGroup::$group),+ }
            }
        }
    };
}
unit_kinds! {
    Hero => Hero,
    Melee => Minion,
    Caster => Minion,
    Siege => Minion,
    Super => Minion,
    Turret => Structure,
    Inhibitor => Structure,
    Nexus => Structure,
    Monster => Monster,
    Ward => Ward,
    Summon => Summon,
}

/// JSON accepts groups and individual kinds. The compiled pack stores concrete kinds only.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TargetKinds(u32);
const _: () = assert!(Kind::ALL.len() <= u32::BITS as usize);
impl TargetKinds {
    pub fn contains(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u32) != 0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}
impl FromIterator<Kind> for TargetKinds {
    fn from_iter<I: IntoIterator<Item = Kind>>(kinds: I) -> Self {
        Self(kinds.into_iter().fold(0, |bits, k| bits | (1 << k as u32)))
    }
}
impl Serialize for TargetKinds {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let kinds: Vec<_> = Kind::ALL
            .iter()
            .copied()
            .filter(|&k| self.contains(k))
            .collect();
        kinds.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for TargetKinds {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if !d.is_human_readable() {
            return Ok(Vec::<Kind>::deserialize(d)?.into_iter().collect());
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Selector {
            Group(UnitGroup),
            Exact(Kind),
        }
        let selectors = Vec::<Selector>::deserialize(d)?;
        Ok(Kind::ALL
            .iter()
            .copied()
            .filter(|&k| {
                selectors.iter().any(|s| match s {
                    Selector::Group(g) => k.group() == *g,
                    Selector::Exact(kind) => k == *kind,
                })
            })
            .collect())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetType {
    Passive,
    #[serde(rename = "Self")]
    SelfCast,
    Direction,
    Ground,
    Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetTeam {
    Ally,
    Enemy,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetFilter {
    pub team: TargetTeam,
    pub kinds: TargetKinds,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellDefinition {
    #[serde(default)]
    pub cooldown_start: crate::phases::CooldownStartPolicy,
    pub channel: Option<crate::phases::Channel>,
    pub windup_multiplier: Option<f64>,
    pub ramp: Option<crate::policies::Ramp>,
    pub lethal_indicator: Option<crate::policies::Hint>,
    pub cooldown_scale: Option<crate::policies::CooldownScale>,
    pub charge: Option<crate::phases::Charge>,
    #[serde(default)]
    pub toggle: bool,
    #[serde(default)]
    pub ammo: Option<AmmoDefinition>,
    #[serde(default)]
    pub indicator: Option<String>,
    #[serde(default)]
    pub can_move_during_cast: bool,
    #[serde(skip)]
    pub(crate) index: Option<Box<crate::actions::EventIndex>>,
    pub effects: Vec<EffectDefinition>,
    pub name: String,
    pub target_type: TargetType,
    pub target_filter: Option<TargetFilter>,
    pub recast: Option<definitions::Recast>,
    pub cast: f64,
    #[serde(default)]
    pub duration_ms: u32,
    pub cooldown_modifier: Option<crate::phases::CooldownModifier>,
    #[serde(
        serialize_with = "crate::phases::write_cost",
        deserialize_with = "crate::phases::read_cost"
    )]
    pub cost: crate::phases::SpellCost,
    pub cd: Vec<f64>,
    #[serde(default)]
    pub stats: BTreeMap<String, Vec<f64>>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDefinition {
    #[serde(default)]
    pub effects: Vec<EffectDefinition>,
    pub id: u16,
    pub name: String,
    pub cost: f64,
    pub sell: f64,
    pub stats: BTreeMap<String, f64>,
    pub group: String,
    pub recipe: Vec<u16>,
    pub source: Source,
}

pub const BLACK_CLEAVER: u16 = 3071;
pub type Ability = SpellDefinition;
pub type Item = ItemDefinition;

impl ItemDefinition {
    #[allow(dead_code)] // Runtime lookup; the build script only validates.
    pub fn effect(&self, event: Trigger) -> &EffectDefinition {
        definitions::binding(&self.effects, event)
    }
}
impl SpellDefinition {
    pub fn aim(&self) -> Aim {
        match self.target_type {
            TargetType::Passive => Aim::Passive,
            TargetType::SelfCast => Aim::SelfCast,
            TargetType::Direction => Aim::Direction,
            TargetType::Ground => Aim::Ground,
            TargetType::Unit => match self.target_filter.map(|f| f.team) {
                Some(TargetTeam::Enemy) => Aim::Enemy,
                Some(TargetTeam::Ally) => Aim::Ally,
                Some(TargetTeam::Any) => Aim::Any,
                None => Aim::Passive, // rejected by valid() before installation
            },
        }
    }
    #[allow(dead_code)] // Runtime lookup; the build script only validates.
    pub fn effect(&self, event: Trigger) -> &EffectDefinition {
        definitions::binding(&self.effects, event)
    }

    pub(crate) fn valid(&self, champ: &str, slot: usize) -> bool {
        self.validate(champ, slot).is_ok()
    }

    pub(crate) fn validate(&self, champ: &str, slot: usize) -> Result<(), String> {
        let name = ["P", "Q", "W", "E", "R"].get(slot).ok_or("invalid slot")?;
        self.validate_slot(champ, slot, crate::graph::EventIndex::compile_spell)
            .map_err(|e| format!("{champ}.{name}: {e}"))
    }

    #[cfg(test)]
    pub(crate) fn validate_legacy(&self, champ: &str, slot: usize) -> Result<(), String> {
        self.validate_slot(champ, slot, crate::graph::EventIndex::compile_graph)
    }

    fn validate_slot(
        &self,
        champ: &str,
        slot: usize,
        compile: fn(&Self) -> Result<crate::graph::EventIndex, String>,
    ) -> Result<(), String> {
        let max = match slot {
            0 => 18,
            4 => 3,
            _ => 5,
        };
        if !matches!(
            (self.target_type, self.target_filter),
            (
                TargetType::Passive
                    | TargetType::Direction
                    | TargetType::Ground
                    | TargetType::SelfCast,
                None
            )
        ) && !matches!((self.target_type,self.target_filter),(TargetType::Unit,Some(f)) if !f.kinds.is_empty())
        {
            return Err("target_filter: expected a nonempty filter only for a unit target".into());
        }
        if !self.ammo.as_ref().is_none_or(|a| {
            slot != 0
                && self.aim() != Aim::Passive
                && a.max > 0
                && (a.recharge.len() == 1 || a.recharge.len() == max)
                && a.recharge.iter().copied().all(valid_period)
                && !self.stats.contains_key("charges")
                && !self.stats.contains_key("recharge")
        }) {
            return Err("ammo: invalid charges or recharge schedule".into());
        }
        let ir = compile(self)?;
        if ir.incomplete {
            for (i, e) in self.effects.iter().enumerate() {
                for (j, op) in e.basic_effects.iter().enumerate() {
                    if let Some(field) = crate::bindings::missing_input(e, op) {
                        return Err(format!(
                            "effects[{i}] {}: basic_effects[{j}] missing {field}",
                            e.key
                        ));
                    }
                }
            }
            return Err("incomplete event graph".into());
        }
        self.validate_plan(ir.plan.as_deref())?;
        crate::bindings::check_handlers(self, ir.plan.as_deref())?;
        if !(self.cost.iter().chain(&self.cd).all(|v| *v >= 0.)
            && self.cast.is_finite()
            && self.cast >= 0.
            && !self.name.is_empty()
            && [&self.cd, &self.cost.mana]
                .into_iter()
                .all(|v| !v.is_empty() && v.len() <= max && v.iter().all(|n| n.is_finite())))
        {
            return Err("invalid name, cast, cost or cd".into());
        }
        crate::spell_contracts::validate_spell(self, champ, slot, max, ir.plan.as_deref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonsterKind {
    Blue,
    Red,
    Gromp,
    Wolf,
    Pup,
    Raptor,
    Chick,
    AncientKrug,
    Krug,
    MiniKrug,
    FirstScuttle,
    Scuttle,
    Infernal,
    Mountain,
    Ocean,
    Cloud,
    Hextech,
    Chemtech,
    Elder,
    Grub,
    Herald,
    Baron,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct JungleRules {
    pub companion_effects: Vec<EffectDefinition>,
    pub sources: BTreeMap<String, Source>,
    pub monsters: Vec<MonsterDef>,
    pub blue_haste: [f64; 18],
    pub red_slow: [f64; 18],
    pub red_regen: [f64; 18],
    pub red_burn: [f64; 18],
    pub baron_ad: [f64; 11],
    pub baron_ap: [f64; 11],
    pub crest_time: f64,
    pub baron_time: f64,
    pub ward_time: [f64; 2],
    pub ward_recharge: [f64; 2],
    pub ward_lockout: f64,
    pub ward_limit: usize,
    pub ward_uses: u8,
    pub ward_range: f64,
    pub ward_health: f64,
    pub ward_bounty: f64,
    pub flash_range: f64,
    pub flash_cd: f64,
    pub heal_range: f64,
    pub heal_cd: f64,
    pub smite_range: f64,
    pub smite_damage: f64,
    pub smite_cd: f64,
    pub smite_recharge: f64,
    pub soft_time: f64,
    pub soft_heal: f64,
    pub reset_grace: f64,
    pub assumptions: JungleEstimates,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct MonsterDef {
    pub kind: MonsterKind,
    pub source: String,
    pub min_level: u8,
    pub initial: f64,
    pub respawn: f64,
    pub leash: f64,
    pub ms: f64,
    pub range: f64,
    pub attack_speed: f64,
    pub radius: f64,
    pub path_radius: f64,
    pub cs: f64,
    pub gold: [f64; 18],
    pub xp: [f64; 18],
    pub hp: [f64; 18],
    pub ad: [f64; 18],
    pub armor: [f64; 18],
    pub mr: [f64; 18],
    pub provisional: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct JungleEstimates {
    pub windup: f64,
    pub patience: f64,
    pub hard_heal: f64,
    pub leash_margin: f64,
    pub ward_visible: f64,
    pub starting_wards: u8,
    pub shrine_sight: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ObjectiveRules {
    pub souls: SoulRules,
    pub sources: BTreeMap<String, Source>,
    pub merc_hp: [f64; 18],
    pub merc_ad: [f64; 18],
    pub merc_armor: [f64; 18],
    pub merc_mr: [f64; 18],
    pub merc_speed: f64,
    pub merc_range: f64,
    pub merc_as: f64,
    pub merc_hit: f64,
    pub merc_gold: f64,
    pub merc_xp: f64,
    pub merc_charge: f64,
    pub merc_cost: f64,
    pub merc_windup: f64,
    pub merc_radius: f64,
    pub eye_drop: f64,
    pub eye_time: f64,
    pub eye_lock: f64,
    pub eye_cast: f64,
    pub eye_delay: f64,
    pub eye_range: f64,
    pub void_duration: f64,
    pub void_tick: f64,
    pub void_damage: [f64; 3],
    pub mite_cd: f64,
    pub mite_speed: f64,
    pub mite_radius: f64,
    pub mite_range: f64,
    pub mite_as: f64,
    pub baron_trigger: f64,
    pub baron_grant: f64,
    pub baron_limit: f64,
    pub baron_ranges: [f64; 4],
    pub baron_sizes: [f64; 4],
    pub baron_attacks: [f64; 4],
    pub baron_bonus: [f64; 4],
    pub baron_speed: [f64; 4],
    pub elder_damage: [f64; 11],
    pub elder_execute: f64,
    pub elder_delay: f64,
    pub elder_lock: f64,
    pub red_duration: f64,
    pub red_slow_time: f64,
    pub attack_reveal: f64,
    pub attack_reveal_range: f64,
    pub estimates: ObjectiveEstimates,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ObjectiveEstimates {
    pub infernal_radius: f64,
    pub hex_radius: f64,
    pub herald_pickup: f64,
    pub merc_charge_range: f64,
    pub merc_sight: f64,
    pub merc_windup: f64,
    pub mite_delay: f64,
    pub mite_windup: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum Route {
    Custom,
    Return,
    Projectile,
    Empower,
    Circle,
    Blink,
    Instant,
    Ray,
    Barrier,
    Fan,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum School {
    True,
    Magic,
    Physical,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Applies {
    Enemies,
    Major,
    Allies,
}
#[allow(dead_code)] // Shared with the standalone content compiler.
impl Ability {
    pub fn controls(&self, kind: definitions::ControlKind) -> bool {
        self.effects.iter().any(|e|matches!(e.basic_effects.first(),Some(definitions::BasicEffect::Control{kind:k,..}) if *k==kind))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SoulRules {
    pub soul_stacks: f64,
    pub infernal: [f64; 4],
    pub infernal_cd: f64,
    pub mountain: [f64; 4],
    pub mountain_delay: f64,
    pub ocean: [f64; 4],
    pub ocean_mp: [f64; 2],
    pub ocean_duration: f64,
    pub ocean_pve: f64,
    pub cloud: [f64; 2],
    pub cloud_cd: f64,
    pub cloud_duration: f64,
    pub chem: f64,
    pub chem_threshold: f64,
    pub chem_stack: f64,
    pub cloud_stack: f64,
    pub hex_damage: [f64; 2],
    pub hex_slow: [f64; 5],
    pub hex_duration: f64,
    pub hex_targets: f64,
    pub hex_cd: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TravelRules {
    pub opening: f64,
    pub refresh: f64,
    pub persist: f64,
    pub fade: f64,
    pub available: f64,
    pub upgrade: f64,
    pub early: f64,
    pub late: f64,
    pub end: f64,
    pub decay: f64,
    pub reborn: f64,
    pub regen: f64,
    pub lock: f64,
    pub combat_radius: f64,
    pub outer_gap: f64,
    pub front_gap: f64,
    pub spawn_radius_estimate: f64,
    pub base_radius_estimate: f64,
    pub lane_width_estimate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoDefinition {
    pub max: u8,
    pub recharge: Vec<f64>,
    pub static_cd: bool,
}
