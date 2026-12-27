//! Deterministic many-to-many effect arbitration. No dependency on rendering or control policy.
//! Changes in this module are made to a local ledger. The world only commits successful batches.
use super::{EntityId, Kind, UnitGroup};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Capabilities(u16);
impl Capabilities {
    const TARGET: u16 = 1;
    const COLLISION: u16 = 2;
    const DAMAGE: u16 = 4;
    pub const CC: u16 = 8;
    const ON_HIT: u16 = 16;
    const ABSORB: u16 = 32;
    pub const BARRIER: Self = Self(Self::COLLISION | Self::ABSORB);
    pub const BODY: Self =
        Self(Self::TARGET | Self::COLLISION | Self::DAMAGE | Self::CC | Self::ON_HIT);
    pub fn of(kind: Kind) -> Self {
        match kind.group() {
            UnitGroup::Hero | UnitGroup::Minion | UnitGroup::Summon | UnitGroup::Monster => {
                Self::BODY
            }
            UnitGroup::Structure => Self(Self::TARGET | Self::DAMAGE | Self::COLLISION),
            UnitGroup::Ward => Self(Self::TARGET | Self::DAMAGE),
        }
    }
    pub fn without(self, mask: u16) -> Self {
        Self(self.0 & !mask)
    }
    pub fn target(self) -> bool {
        self.0 & Self::TARGET != 0
    }
    pub fn collision(self) -> bool {
        self.0 & Self::COLLISION != 0
    }
    pub fn damage(self) -> bool {
        self.0 & Self::DAMAGE != 0
    }
    pub fn control(self) -> bool {
        self.0 & Self::CC != 0
    }
    pub fn on_hit(self) -> bool {
        self.0 & Self::ON_HIT != 0
    }
    pub fn blocks(self) -> bool {
        self.0 & Self::ABSORB != 0
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub when: u32,
    pub id: EntityId,
    pub caps: Capabilities,
}
pub fn pierce(list: impl IntoIterator<Item = Contact>, limit: usize) -> Vec<EntityId> {
    let mut hits = Vec::new();
    let mut candidates: Vec<_> = list.into_iter().filter(|c| c.caps.collision()).collect();
    candidates.sort_by_key(|c| (c.when, !c.caps.blocks(), c.id));
    for c in candidates {
        if hits.len() == limit || c.caps.blocks() {
            break;
        }
        if !hits.contains(&c.id) {
            hits.push(c.id)
        }
    }
    hits
}

/// Assign indivisible remainders by explicit role priority, never by storage order.
pub fn split(amount: u32, targets: &[(u32, EntityId)]) -> Result<Vec<(EntityId, u32)>, Fault> {
    let n = u32::try_from(targets.len()).map_err(|_| Fault::Invalid)?;
    let mut v = targets.to_vec();
    v.sort_by_key(|t| t.0);
    if n == 0
        || v.windows(2).any(|p| p[0].0 == p[1].0)
        || v.iter().map(|v| v.1).collect::<BTreeSet<_>>().len() != v.len()
    {
        return Err(Fault::Invalid);
    }
    Ok(v.into_iter()
        .enumerate()
        .map(|(i, (_, id))| (id, amount / n + u32::from((i as u32) < amount % n)))
        .collect())
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub hp: f64,
    pub cap: f64,
    pub shield: f64,
    pub magic_shield: f64,
    /// Absorbs magic without conferring CC immunity.
    pub magic_only: f64,
    /// A threshold-only shield protects the part *below* the threshold.
    pub threshold_shield: Option<(f64, f64)>,
    pub overheal: f64,
    pub blood_cap: f64,
    pub lifeline: Option<(f64, f64)>,
    pub block: bool,
    pub shared: Option<u64>,
    pub reflect: f64,
}
impl Health {
    pub fn new(hp: f64) -> Self {
        Self {
            hp,
            cap: hp,
            shield: 0.,
            magic_shield: 0.,
            magic_only: 0.,
            threshold_shield: None,
            overheal: 0.,
            blood_cap: 0.,
            lifeline: None,
            block: false,
            shared: None,
            reflect: 0.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ledger {
    pub health: BTreeMap<EntityId, Health>,
    pub resources: BTreeMap<u64, f64>,
}
impl Ledger {
    pub fn new(iter: impl IntoIterator<Item = (EntityId, Health)>) -> Self {
        Self {
            health: iter.into_iter().collect(),
            resources: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Shield,
    Block,
    Damage,
}
/// Inputs for one hit, sampled once before the batch commits. Outcome fields
/// (credit, shield/CC block, absorption, HP loss and death) live on Applied.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct DamageContext {
    pub tag: crate::AttackTag,
    pub damage_type: crate::DamageType,
    pub projectile: bool,
    pub area: bool,
    pub reflected: bool,
    pub cast: Option<u64>,
    pub producer: Option<u8>,
    pub skill: Option<(crate::Champion, crate::Slot, u8)>,
    pub source_kind: Option<Kind>,
    pub target_kind: Kind,
    pub source_position: Option<crate::Point>,
    pub target_position: crate::Point,
    pub source_life: Option<u32>,
    pub target_life: u32,
    /// Original amount from the action before on-hit bonuses.
    pub raw_damage: f64,
    /// Attacker-side amount before target defenses.
    pub pre_mitigation: f64,
    /// Amount submitted to the shield/HP ledger.
    pub post_mitigation: f64,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub(crate) struct DamageCause {
    pub root: u64,
    pub parent: u64,
    pub depth: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct Proposal {
    pub context: Option<DamageContext>,
    /// Only set by the ledger for a generated reflection.
    reflected_from: Option<u64>,
    pub when: u32,
    pub key: u64,
    pub source: EntityId,
    pub target: EntityId,
    pub amount: f64,
    pub op: Op,
    pub once: Option<u64>,
    pub credit: Option<EntityId>,
    pub vamp: f64,
    pub magic: bool,
    pub nonlethal: bool,
    pub delay_death: bool,
    pub raw: bool,
}
impl Proposal {
    pub fn hit(when: u32, key: u64, source: EntityId, target: EntityId, amount: f64) -> Self {
        Self {
            context: None,
            reflected_from: None,
            when,
            key,
            source,
            target,
            amount,
            op: Op::Damage,
            once: None,
            credit: Some(source),
            vamp: 0.,
            magic: false,
            nonlethal: false,
            delay_death: false,
            raw: false,
        }
    }
    pub fn grant(
        when: u32,
        key: u64,
        source: EntityId,
        target: EntityId,
        amount: f64,
        block: bool,
    ) -> Self {
        Self {
            op: if block { Op::Block } else { Op::Shield },
            ..Self::hit(when, key, source, target, amount)
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Applied {
    /// Monotonic within a World. Standalone resolution numbers one batch.
    pub event_id: u64,
    /// Causal IDs use the same namespace as event_id. root and parent below
    /// are proposal keys into the current ledger, never cross-batch event IDs.
    pub root_event_id: u64,
    pub parent_event_id: Option<u64>,
    pub depth: u16,
    pub context: Option<DamageContext>,
    pub source: EntityId,
    pub target: EntityId,
    pub root: u64,
    pub parent: Option<u64>,
    pub credited: Option<EntityId>,
    pub when: u32,
    pub absorbed: f64,
    pub blocked: bool,
    pub cc_blocked: bool,
    pub loss: f64,
    pub overkill: f64,
    pub lethal: bool,
    pub deferred: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Resolution {
    pub ledger: Ledger,
    pub entries: Vec<Applied>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Invalid,
    Budget { root: u64, round: u16 },
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub max_events: usize,
    pub max_depth: u16,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_events: 65536,
            max_depth: 16,
        }
    }
}

pub fn resolve(before: &Ledger, intents: &[Proposal], limits: Limits) -> Result<Resolution, Fault> {
    let mut ledger = before.clone();
    let mut entries = Vec::with_capacity(intents.len().min(limits.max_events));
    let mut order = intents.to_vec();
    let mut unique = BTreeSet::new();
    let mut used = BTreeSet::new();
    for p in &order {
        if !unique.insert(p.key)
            || !ledger.health.contains_key(&p.target)
            || p.amount < 0.
            || !p.amount.is_finite()
            || !(0.0..=1.0).contains(&p.vamp)
        {
            return Err(Fault::Invalid);
        }
    }
    for h in ledger.health.values() {
        if ![
            h.hp,
            h.cap,
            h.shield,
            h.magic_shield,
            h.magic_only,
            h.overheal,
            h.blood_cap,
            h.reflect,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.)
            || h.hp > h.cap
            || h.shared
                .is_some_and(|id| !ledger.resources.contains_key(&id))
        {
            return Err(Fault::Invalid);
        }
    }
    if ledger.resources.values().any(|&v| !v.is_finite() || v < 0.) {
        return Err(Fault::Invalid);
    }
    order.sort_unstable_by_key(|p| (p.when, p.op, p.key));
    let mut processed = 0usize;
    for group in order.chunk_by(|a, b| a.when == b.when) {
        // Atomic contacts use the same source snapshot. First apply grants, then debit shared balances.
        let mut pending: Vec<_> = group.to_vec();
        let mut round = 0;
        while !pending.is_empty() {
            let mut next = Vec::new();
            let mut heals = Vec::new();
            let mut died_here = BTreeSet::new();
            for p in pending {
                processed += 1;
                if processed > limits.max_events || round > limits.max_depth {
                    return Err(Fault::Budget { root: p.key, round });
                }
                if let Some(token) = p.once
                    && !used.insert((p.source, p.target, token))
                {
                    continue;
                }
                let Some(h) = ledger.health.get_mut(&p.target) else {
                    continue;
                };
                // Simultaneous contacts remain in the ledger as overkill. A later wave
                // cannot damage a target which was already dead at its start.
                if h.hp <= 0. && !died_here.contains(&p.target) {
                    continue;
                }
                match p.op {
                    Op::Block => {
                        h.block = true;
                        continue;
                    }
                    Op::Shield => {
                        h.shield += p.amount;
                        if !h.shield.is_finite() {
                            return Err(Fault::Invalid);
                        }
                        continue;
                    }
                    Op::Damage => {}
                }
                let blocked = !p.raw && std::mem::take(&mut h.block);
                // Black Shield stops CC even when this contact consumes its last point.
                let cc_blocked = blocked || h.magic_shield > 0.;
                let mut absorbed = if blocked { p.amount } else { 0. };
                if !blocked && !p.raw {
                    if p.magic {
                        let pure = p.amount.min(h.magic_only);
                        h.magic_only -= pure;
                        absorbed += pure;
                        let magic = (p.amount - pure).min(h.magic_shield);
                        h.magic_shield -= magic;
                        absorbed += magic;
                    }
                    let ordinary = (p.amount - absorbed).min(h.shield);
                    h.shield -= ordinary;
                    absorbed += ordinary;
                    let blood = (p.amount - absorbed).min(h.overheal);
                    h.overheal -= blood;
                    absorbed += blood;
                    if let Some(key) = h.shared {
                        let bal = ledger.resources.get_mut(&key).ok_or(Fault::Invalid)?;
                        let share = (*bal).min(p.amount - absorbed);
                        *bal -= share;
                        absorbed += share
                    }
                }
                let mut raw = (p.amount - absorbed).max(0.);
                if !p.raw
                    && raw > 0.
                    && let Some((fraction, amount)) = h.threshold_shield
                {
                    if !(0.0..=1.).contains(&fraction) || !amount.is_finite() || amount < 0. {
                        return Err(Fault::Invalid);
                    }
                    let exposed = (h.hp - h.cap * fraction).max(0.);
                    if raw > exposed {
                        h.threshold_shield = None;
                        let n = (raw - exposed).min(amount);
                        raw -= n;
                        absorbed += n;
                        h.shield += amount - n;
                    }
                }
                if !p.raw
                    && raw > 0.
                    && let Some((threshold, shield)) = h.lifeline
                    && h.hp - raw < threshold * h.cap
                {
                    if !(0.0..=1.).contains(&threshold) || shield < 0. || !shield.is_finite() {
                        return Err(Fault::Invalid);
                    }
                    h.lifeline = None;
                    let n = shield.min(raw);
                    raw -= n;
                    absorbed += n;
                    h.shield += shield - n;
                }
                let deferred = p.delay_death && h.hp > 0. && raw >= h.hp;
                let loss = if p.nonlethal || deferred {
                    (h.hp - 1.).max(0.).min(raw)
                } else {
                    h.hp.min(raw)
                };
                if deferred {
                    h.hp = h.cap.min(1.)
                } else {
                    h.hp -= loss
                }
                let lethal = loss > 0. && h.hp <= 0.;
                if lethal {
                    died_here.insert(p.target);
                }
                let event_id = entries.len() as u64 + 1;
                entries.push(Applied {
                    event_id,
                    root_event_id: p.reflected_from.unwrap_or(event_id),
                    parent_event_id: p.reflected_from,
                    depth: u16::from(p.reflected_from.is_some()),
                    context: p.context,
                    source: p.source,
                    target: p.target,
                    root: p.key,
                    parent: (round > 0).then_some(p.key),
                    credited: p.credit,
                    when: p.when,
                    absorbed,
                    blocked,
                    cc_blocked,
                    loss,
                    overkill: raw - loss,
                    lethal,
                    deferred,
                });
                if loss > 0.
                    && round == 0
                    && h.reflect > 0.
                    && ledger.health.contains_key(&p.source)
                {
                    let reflected = loss * ledger.health[&p.target].reflect;
                    if !reflected.is_finite() {
                        return Err(Fault::Invalid);
                    }
                    let mut bounce = Proposal::hit(p.when, p.key, p.target, p.source, reflected);
                    bounce.reflected_from = Some(event_id);
                    next.push(bounce)
                }
                if loss > 0. && p.vamp > 0. {
                    heals.push((p.source, loss * p.vamp))
                }
            }
            for (id, amount) in heals {
                if let Some(h) = ledger.health.get_mut(&id)
                    && h.hp > 0.
                {
                    let restored = h.hp + amount;
                    if restored > h.cap && h.blood_cap > 0. {
                        h.overheal = (h.overheal + (restored - h.cap)).min(h.blood_cap)
                    }
                    h.hp = restored.min(h.cap)
                }
            }
            pending = next;
            round += 1
        }
    }
    Ok(Resolution { ledger, entries })
}
