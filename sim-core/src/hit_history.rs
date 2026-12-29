//! A history belongs to a contact window, not a champion. A missile leg and a
//! dash own local histories. Sibling missiles can also share one per cast.
use crate::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct HitHistory(Vec<(EntityId, u32)>);

impl HitHistory {
    pub fn claim(&mut self, target: EntityId, life: u32) -> bool {
        if self.0.contains(&(target, life)) {
            return false;
        }
        self.0.push((target, life));
        true
    }
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn next_pass(&mut self) {
        self.0.clear()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Window {
    // Claims only the triggered item effect. The hit still deals damage.
    ItemTick {
        item: u16,
        tick: u32,
    },
    Cast {
        id: u64,
        effect: u16,
        pass: u16,
    },
    Flight {
        projectile: EntityId,
        returning: bool,
    },
    Area {
        cast: u64,
        due: u32,
    },
    Pulse {
        id: u64,
        due: u32,
    },
    Scheduled {
        event: u64,
        slot: u16,
    },
    AreaPulse {
        cast: u64,
        due: u32,
    },
}
impl Window {
    pub fn cast(id: u64) -> Self {
        Self::Cast {
            id,
            effect: 0,
            pass: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct HitKey {
    pub window: Window,
    pub source: EntityId,
    pub target: EntityId,
    pub life: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct CastHits(BTreeSet<HitKey>);
impl CastHits {
    pub fn claim(&mut self, key: HitKey) -> bool {
        self.0.insert(key)
    }
    // All phases in the tick share claims. Pulse generation advances its
    // persistent clock. A projectile cast stays live across ticks.
    pub fn retain_active(&mut self, active: impl Iterator<Item = u64>) {
        if self.0.is_empty() {
            return;
        }
        self.0
            .retain(|key| matches!(key.window, Window::Cast { .. }));
        if self.0.is_empty() {
            return;
        }
        let active: BTreeSet<_> = active.collect();
        self.0
            .retain(|key| matches!(key.window,Window::Cast{id,..} if active.contains(&id)));
    }
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
