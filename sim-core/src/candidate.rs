//! Test-only catalog. The full path never filters a submitted operation.
//! Partial fixtures are deliberately unverified and have a separate snapshot identity.
use crate::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

impl Champion {
    pub(crate) const CANDIDATES: [Self; 7] = [
        Self::Malphite,
        Self::Soraka,
        Self::Gragas,
        Self::Tristana,
        Self::XinZhao,
        Self::Jax,
        Self::ChoGath,
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub(crate) struct Proof {
    pub fingerprint: [u8; 32],
    pub operations: [usize; 5],
}
pub(crate) fn proof(slots: &[Ability; 5]) -> Proof {
    // The compiled index is skipped in the authored representation.
    Proof {
        fingerprint: Sha256::digest(bincode::serialize(slots).unwrap()).into(),
        operations: slots
            .each_ref()
            .map(|s| s.effects.iter().map(|e| e.basic_effects.len()).sum()),
    }
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct Candidate {
    slots: [Option<Ability>; 5],
    original: Option<Proof>,
}
pub(crate) type Registry = BTreeMap<u8, Box<Candidate>>;

impl Rules {
    pub(crate) fn install_partial(&mut self, c: Champion, slots: [Option<Ability>; 5]) {
        self.install_test_kit(
            c,
            Candidate {
                slots,
                original: None,
            },
        );
    }
    fn install_test_kit(&mut self, c: Champion, kit: Candidate) {
        // Some negative tests override a registered kit in a private copy.
        // Such a World still has a test-only snapshot identity.
        assert!(Champion::CANDIDATES.contains(&c) || Champion::ALL.contains(&c));
        let stat = self
            .champions
            .iter()
            .position(|s| s.key == c.key())
            .unwrap();
        // The live stat prefix and registered wire IDs stay untouched.
        self.champions.swap(c as usize, stat);
        assert!(self.candidates.insert(c as u8, Box::new(kit)).is_none());
    }
    pub(crate) fn candidate_slot(&self, c: Champion, index: usize) -> Option<&Ability> {
        self.candidates.get(&(c as u8))?.slots[index].as_ref()
    }
    pub(crate) fn test_spell_mut(&mut self, c: Champion, slot: Slot) -> &mut Ability {
        if (c as usize) < Champion::COUNT && !self.candidates.contains_key(&(c as u8)) {
            self.install_partial(c, self.kits[c as usize].spells.clone().map(Some));
        }
        let row = self.candidates.get_mut(&(c as u8)).unwrap();
        // A mutation experiment must not claim intact-source evidence.
        row.original = None;
        row.slots[slot.index() + 1].as_mut().unwrap()
    }
    pub(crate) fn candidate_proof(&self, c: Champion) -> Option<Proof> {
        self.candidates.get(&(c as u8))?.original
    }
    pub(crate) fn accepts_roster(&self, roster: &Roster) -> bool {
        roster.iter().all(|c| {
            (*c as usize) < Champion::COUNT
                || (self.candidates.contains_key(&(*c as u8))
                    && self.champions[*c as usize].key == c.key())
        })
    }
    pub(crate) fn test_fingerprint(&self) -> [u8; 32] {
        let mut h = Sha256::new()
            .chain_update(b"candidate-snapshot-v1\0")
            .chain_update(version::FINGERPRINT);
        for (&i, kit) in &self.candidates {
            h.update([i]);
            h.update(bincode::serialize(&(&self.champions[usize::from(i)], kit)).unwrap());
        }
        h.finalize().into()
    }
}

pub(crate) fn full_world(cfg: Config) -> Result<World, Reject> {
    // Load benchmarks force a different lineup before spawning.
    if !matches!(cfg.map, MapKind::Fixture | MapKind::Rift) {
        return Err(Reject::InvalidConfig);
    }
    let input: Vec<Kit> =
        serde_json::from_slice(include_bytes!("../../content/reserve/abilities.json")).unwrap();
    let mut packed: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    let catalog = read_catalog(PACK)?;
    reserve::validate(&packed, &catalog).map_err(|_| Reject::InvalidConfig)?;
    let mut rules = Rules::from_validated(catalog, shared_rules().hash);
    for c in cfg.roster {
        if (c as usize) < Champion::COUNT || rules.candidates.contains_key(&(c as u8)) {
            continue;
        }
        let row = packed
            .iter()
            .position(|k| k.key == c.key())
            .ok_or(Reject::InvalidConfig)?;
        let mut kit = packed.swap_remove(row);
        let raw = input
            .iter()
            .find(|k| k.key == c.key())
            .ok_or(Reject::InvalidConfig)?;
        let original = proof(&raw.spells);
        kit.index_spells().map_err(|_| Reject::InvalidConfig)?;
        if proof(&kit.spells) != original {
            return Err(Reject::InvalidConfig);
        }
        rules.install_test_kit(
            c,
            Candidate {
                slots: kit.spells.map(Some),
                original: Some(original),
            },
        );
    }
    if rules.candidates.is_empty() {
        return Err(Reject::InvalidConfig);
    }
    rules.hash = rules.test_fingerprint();
    World::new_using(Route::new(1, 1), cfg, Arc::new(rules))
}
