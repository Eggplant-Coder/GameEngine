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
    #[cfg(test)]
    pub(crate) candidates: candidate::Registry,
    /// Stable wire-ID prefix, followed by unregistered stat rows sorted by key.
    pub champions: Box<[ChampionDef]>,
    pub general: General,
    pub lane: LaneRules,
    pub jungle: JungleRules,
    pub objectives: ObjectiveRules,
    /// Exactly one validated kit per playable ID. Does not include stats-only entries.
    pub kits: Box<[Kit]>,
    pub items: std::collections::BTreeMap<u16, Item>,
    pub(crate) carve: effects::SharedStackRule,
    pub hash: [u8; 32],
}
pub const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rules.ldb"));
pub fn read_catalog(bytes: &[u8]) -> Result<Catalog, Reject> {
    use bincode::Options;
    if bytes.len() < 48
        || bytes.len() > 64 * 1024 * 1024
        || &bytes[..4] != PACK_MAGIC
        || bytes[4..8] != PACK_VERSION.to_le_bytes()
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
            let catalog = read_catalog(PACK).expect("validated tables");
            let hash = *include_bytes!(concat!(env!("OUT_DIR"), "/rules.hash"));
            Arc::new(Rules::from_validated(catalog, hash))
        })
        .clone()
}
impl Rules {
    // Resolve JSON keys only at load time. The simulation keeps constant-time
    // array indexing, regardless of file order or the number of reserve rows.
    pub(crate) fn from_validated(catalog: Catalog, hash: [u8; 32]) -> Self {
        let Catalog {
            mut champions,
            general,
            lane,
            jungle,
            objectives,
            mut kits,
            items,
        } = catalog;
        let id = |key: &str| Champion::from_key(key).map_or(Champion::COUNT, |c| c as usize);
        champions
            .sort_unstable_by(|a, b| id(&a.key).cmp(&id(&b.key)).then_with(|| a.key.cmp(&b.key)));
        kits.sort_unstable_by_key(|kit| id(&kit.key));
        for kit in &mut kits {
            kit.index_spells().expect("validated spell bindings");
        }
        Self {
            #[cfg(test)]
            candidates: Default::default(),
            champions: champions.into_boxed_slice(),
            kits: kits.into_boxed_slice(),
            carve: effects::SharedStackRule::carve(&items),
            items: items.into_iter().map(|item| (item.id, item)).collect(),
            general,
            lane,
            jungle,
            objectives,
            hash,
        }
    }
    pub fn champion_by_key(&self, key: &str) -> Option<&ChampionDef> {
        if let Some(id) = Champion::from_key(key) {
            return self.champions.get(id as usize);
        }
        let extra = &self.champions[Champion::COUNT..];
        #[cfg(test)]
        if !self.candidates.is_empty() {
            return extra.iter().find(|row| row.key == key);
        }
        extra
            .binary_search_by(|entry| entry.key.as_str().cmp(key))
            .ok()
            .map(|i| &extra[i])
    }
    pub fn spell(&self, c: Champion, slot: Slot) -> Option<&Ability> {
        #[cfg(test)]
        if c as usize >= Champion::COUNT || self.candidates.contains_key(&(c as u8)) {
            return self.candidate_slot(c, slot.index() + 1);
        }
        self.kits
            .get(c as usize)
            .map(|k| &k.spells[slot.index() + 1])
    }
    pub(crate) fn spin_recast_tick(&self, spin: &state::Spin) -> u32 {
        let e = self.spell(Champion::Garen, Slot::E).unwrap();
        spin.start + at(e.stat("recast", spin.rank))
    }
    pub(crate) fn try_passive(&self, c: Champion) -> Option<&Ability> {
        #[cfg(test)]
        if c as usize >= Champion::COUNT || self.candidates.contains_key(&(c as u8)) {
            return self.candidate_slot(c, 0);
        }
        self.kits.get(c as usize).map(|k| &k.spells[0])
    }
    pub fn passive(&self, c: Champion) -> &Ability {
        self.try_passive(c).expect("playable passive")
    }
    pub(crate) fn snapshot_fingerprint(&self) -> [u8; 32] {
        #[cfg(test)]
        if !self.candidates.is_empty() {
            return self.test_fingerprint();
        }
        version::FINGERPRINT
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
                !e.listens(Trigger::OnMinorHit)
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
            BasicEffect::Control{policy:None,kind} if *kind==k)
                })
            })
            .expect("validated control")
    }
    pub(crate) fn counter(&self) -> &EffectDefinition {
        self.effects
            .iter()
            .find(|e| matches!(e.basic_effects.first(), Some(BasicEffect::UpdateCounter(_))))
            .expect("validated counter")
    }
    pub(crate) fn mana_refund(&self, cost: f64) -> f64 {
        self.effects
            .iter()
            .flat_map(|e| &e.basic_effects)
            .find_map(|op| match op {
                BasicEffect::RestoreMana(policies::Mana::Flat {
                    amount,
                    refund_cost,
                }) => Some(amount + if *refund_cost { cost } else { 0. }),
                BasicEffect::RestoreMana(policies::Mana::PaidFraction { fraction }) => {
                    Some(cost * fraction)
                }
                _ => None,
            })
            .expect("validated mana refund")
    }
    pub(crate) fn base_damage(&self, ctx: Inputs) -> f64 {
        self.primary().damage(ctx)
    }
    pub fn stat(&self, key: &str, rank: u8) -> f64 {
        self.value(key, rank)
            .unwrap_or_else(|| panic!("missing {}.{}", self.name, key))
    }
    pub fn value(&self, key: &str, rank: u8) -> Option<f64> {
        if key == "range_bonus"
            && let Some(composition::Plan::TimedForm { form, .. }) = self.composition()
        {
            return Some(self.effects[usize::from(*form)].modifier(StatChange::AttackRange, rank));
        }
        self.stats
            .get(key)
            .map(|v| ranked(v, rank))
            .or_else(|| self.action_value(key))
    }
    pub fn mana(&self, rank: u8) -> f64 {
        ranked(&self.cost, rank)
    }
    pub fn cooldown(&self, rank: u8) -> u32 {
        self.cooldown_with_haste(rank, 0.)
    }
    pub fn cooldown_with_haste(&self, rank: u8, haste: f64) -> u32 {
        self.cooldown_at(rank, haste, 0)
    }
    pub(crate) fn cooldown_at(&self, rank: u8, haste: f64, stacks: u32) -> u32 {
        cooldown::duration(self.base_cooldown_seconds(rank, stacks), haste)
    }
    pub(crate) fn base_cooldown_seconds(&self, rank: u8, stacks: u32) -> f64 {
        let mut seconds = ranked(&self.cd, rank);
        if let Some(scale) = &self.cooldown_scale {
            seconds *= scale
                .multiplier_per_step
                .powf((stacks / u32::from(scale.stack_step)) as f64);
        }
        seconds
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
