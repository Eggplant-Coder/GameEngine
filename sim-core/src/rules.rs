use crate::catalog::*;
use crate::*;
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};

impl General {
    pub fn growth(&self, level: u8) -> f64 {
        let n = level.saturating_sub(1) as f64;
        n * (self.growth_start + self.growth_step * n)
    }
}
#[derive(Debug)]
pub struct Rules {
    pub champions: [ChampionDef; SEATS],
    pub general: General,
    pub lane: LaneRules,
    pub jungle: JungleRules,
    pub objectives: ObjectiveRules,
    pub kits: [Option<Kit>; SEATS],
    pub items: std::collections::BTreeMap<u16, Item>,
    pub(crate) carve: effects::SharedStackRule,
    pub hash: [u8; 32],
}
pub const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rules.ldb"));
pub fn read_catalog(bytes: &[u8]) -> Result<Catalog, Reject> {
    use bincode::Options;
    if bytes.len() < 48
        || bytes.len() > 64 * 1024 * 1024
        || &bytes[..4] != b"LDB8"
        || bytes[4..8] != 8u32.to_le_bytes()
        || bytes[8..12] != TICK_MS.to_le_bytes()
    {
        return Err(Reject::WrongVersion);
    }
    if bytes[12..16] != ((bytes.len() - 48) as u32).to_le_bytes()
        || bytes[16..48] != Sha256::digest(&bytes[48..])[..]
    {
        return Err(Reject::InvalidConfig);
    }
    let c: Catalog = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(64 * 1024 * 1024)
        .reject_trailing_bytes()
        .deserialize(&bytes[48..])
        .map_err(|_| Reject::InvalidConfig)?;
    if !c.valid() {
        return Err(Reject::InvalidConfig);
    }
    Ok(c)
}
pub fn shared_rules() -> Arc<Rules> {
    static SHARED: OnceLock<Arc<Rules>> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let Catalog {
                champions,
                general,
                lane,
                jungle,
                objectives,
                kits,
                items,
            } = read_catalog(PACK).expect("validated tables");
            let hash = *include_bytes!(concat!(env!("OUT_DIR"), "/rules.hash"));
            for (c, def) in Champion::ALL.iter().zip(&champions) {
                assert_eq!(c.key(), def.key)
            }
            let mut by_champ = std::array::from_fn(|_| None);
            for kit in kits {
                let index = champions.iter().position(|c| c.key == kit.key).unwrap();
                by_champ[index] = Some(kit);
            }
            Arc::new(Rules {
                kits: by_champ,
                carve: effects::SharedStackRule::carve(&items),
                items: items.into_iter().map(|item| (item.id, item)).collect(),
                champions,
                general,
                lane,
                jungle,
                objectives,
                hash,
            })
        })
        .clone()
}
impl Rules {
    pub fn spell(&self, c: Champion, slot: Slot) -> Option<&Ability> {
        self.kits[c as usize]
            .as_ref()
            .map(|k| &k.spells[slot.index() + 1])
    }
    pub(crate) fn spin_recast_tick(&self, spin: &state::Spin) -> u32 {
        let e = self.spell(Champion::Garen, Slot::E).unwrap();
        spin.start + at(e.stat("recast", spin.rank))
    }
    pub fn passive(&self, c: Champion) -> &Ability {
        &self.kits[c as usize]
            .as_ref()
            .expect("published kit")
            .spells[0]
    }
}
fn ranked(values: &[f64], rank: u8) -> f64 {
    values[(rank.saturating_sub(1) as usize).min(values.len() - 1)]
}
impl From<School> for crate::combat::DamageType {
    fn from(value: School) -> Self {
        match value {
            School::Magic => Self::Magic,
            School::Physical => Self::Physical,
            School::True => Self::True,
        }
    }
}
impl Ability {
    // These selectors operate on the small, type-checked definition local to the
    // spell. A trigger may have multiple outcomes with different lifetimes.
    pub(crate) fn primary(&self) -> &EffectDefinition {
        self.effects
            .iter()
            .find(|e| {
                e.trigger != Trigger::OnMinorHit
                    && matches!(
                        e.basic_effects.first(),
                        Some(BasicEffect::Damage { .. } | BasicEffect::Shield { .. })
                    )
            })
            .expect("validated primary hit or shield")
    }
    pub(crate) fn modifier(&self, k: StatChange, index: u8) -> f64 {
        self.stat_rule(k).modifier(k, index)
    }
    pub(crate) fn stat_rule(&self, k: StatChange) -> &EffectDefinition {
        self.effects
            .iter()
            .find(|e| {
                e.basic_effects.iter().any(|op| {
                    matches!(op,
            BasicEffect::ModifyStat{stat,..} if *stat==k)
                })
            })
            .expect("validated stat")
    }
    pub(crate) fn control_rule(&self, k: ControlKind) -> &EffectDefinition {
        self.effects
            .iter()
            .find(|e| {
                e.basic_effects.iter().any(|op| {
                    matches!(op,
            BasicEffect::Control{kind} if *kind==k)
                })
            })
            .expect("validated control")
    }
    pub(crate) fn counter(&self) -> &EffectDefinition {
        self.effects
            .iter()
            .find(|e| matches!(e.basic_effects.first(), Some(BasicEffect::Counter {})))
            .expect("validated counter")
    }
    pub(crate) fn mana_refund(&self, cost: f64) -> f64 {
        self.effects
            .iter()
            .flat_map(|e| &e.basic_effects)
            .find_map(|op| match op {
                BasicEffect::RestoreMana {
                    amount,
                    refund_cost,
                } => Some(amount + if *refund_cost { cost } else { 0. }),
                BasicEffect::RefundManaFraction { fraction } => Some(cost * fraction),
                _ => None,
            })
            .expect("validated mana refund")
    }
    pub(crate) fn base_damage(&self, ctx: Inputs) -> f64 {
        self.primary().damage(ctx)
    }
    pub fn stat(&self, key: &str, rank: u8) -> f64 {
        ranked(
            self.stats
                .get(key)
                .unwrap_or_else(|| panic!("missing {}.{}", self.name, key)),
            rank,
        )
    }
    pub fn value(&self, key: &str, rank: u8) -> Option<f64> {
        self.stats.get(key).map(|v| ranked(v, rank))
    }
    pub fn mana(&self, rank: u8) -> f64 {
        ranked(&self.cost, rank)
    }
    pub fn cooldown(&self, rank: u8) -> u32 {
        self.cooldown_with_haste(rank, 0.)
    }
    pub fn cooldown_with_haste(&self, rank: u8, haste: f64) -> u32 {
        at(ranked(&self.cd, rank) * 100. / (100. + haste))
    }
}
pub fn resisted(raw: f64, armor: f64) -> f64 {
    raw.max(0.)
        * if armor >= 0. {
            100. / (100. + armor)
        } else {
            2. - 100. / (100. - armor)
        }
}
