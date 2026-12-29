use crate::EntityId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    generation: u32,
    row: Option<u32>,
}

/// A dense component pool. Physical order must never decide logical tie breaks.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool<T> {
    slots: Vec<Entry>,
    free: Vec<u32>,
    ids: Vec<EntityId>,
    values: Vec<T>,
}
impl<T> Pool<T> {
    // Include future identity allocation, but never physical row offsets.
    pub(crate) fn replay_rows(&self) -> impl Serialize + '_
    where
        T: Serialize,
    {
        let mut rows: Vec<_> = self.iter().collect();
        rows.sort_unstable_by_key(|row| row.0);
        (
            self.slots.iter().map(|s| s.generation).collect::<Vec<_>>(),
            &self.free,
            rows,
        )
    }
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: Vec::with_capacity(capacity),
            free: vec![],
            ids: Vec::with_capacity(capacity),
            values: Vec::with_capacity(capacity),
        }
    }
    pub fn capacity(&self) -> usize {
        self.values.capacity()
    }
    pub fn len(&self) -> usize {
        self.values.len()
    }
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
    pub fn insert(&mut self, x: T) -> EntityId {
        let slot = self.free.pop().unwrap_or_else(|| {
            let id = u32::try_from(self.slots.len()).expect("pool slot count");
            self.slots.push(Entry {
                generation: 1,
                row: None,
            });
            id
        });
        let entry = &mut self.slots[slot as usize];
        let id = EntityId {
            slot,
            generation: entry.generation,
        };
        entry.row = Some(self.values.len() as u32);
        self.ids.push(id);
        self.values.push(x);
        id
    }
    /// Pending actions may refer to an earlier occupant of a recycled slot.
    pub(crate) fn known_generation(&self, id: EntityId) -> bool {
        id.generation > 0
            && self.slots.get(id.slot as usize).is_some_and(|slot| {
                id.generation < slot.generation
                    || (id.generation == slot.generation
                        && (slot.row.is_some() || slot.generation == u32::MAX))
            })
    }
    fn row(&self, id: EntityId) -> Option<usize> {
        let entry = self.slots.get(id.slot as usize)?;
        if entry.generation != id.generation {
            return None;
        }
        entry.row.map(|r| r as usize)
    }
    pub fn get(&self, id: EntityId) -> Option<&T> {
        self.values.get(self.row(id)?)
    }
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut T> {
        let i = self.row(id)?;
        self.values.get_mut(i)
    }
    pub fn remove(&mut self, id: EntityId) -> Option<T> {
        let i = self.row(id)?;
        self.ids.swap_remove(i);
        let value = self.values.swap_remove(i);
        if i < self.len() {
            self.slots[self.ids[i].slot as usize].row = Some(i as u32)
        }
        let entry = &mut self.slots[id.slot as usize];
        entry.row = None;
        if let Some(next) = entry.generation.checked_add(1) {
            entry.generation = next;
            self.free.push(id.slot)
        }
        Some(value)
    }
    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.ids.iter().copied().zip(&self.values)
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (EntityId, &mut T)> {
        self.ids.iter().copied().zip(&mut self.values)
    }
    pub fn ids(&self) -> &[EntityId] {
        &self.ids
    }
    pub fn valid(&self) -> bool {
        if self.ids.len() != self.values.len() || self.free.len() > self.slots.len() {
            return false;
        }
        let mut free = vec![false; self.slots.len()];
        for &s in &self.free {
            if s as usize >= free.len() || free[s as usize] {
                return false;
            }
            free[s as usize] = true;
        }
        self.slots.iter().enumerate().all(|(i, e)| {
            e.generation != 0
                && match e.row {
                    Some(r) => {
                        !free[i]
                            && self.ids.get(r as usize)
                                == Some(&EntityId {
                                    slot: i as u32,
                                    generation: e.generation,
                                })
                    }
                    None => free[i] || e.generation == u32::MAX,
                }
        }) && self
            .ids
            .iter()
            .enumerate()
            .all(|(i, &id)| self.row(id) == Some(i))
    }
}
impl<T> std::ops::Index<EntityId> for Pool<T> {
    type Output = T;
    fn index(&self, id: EntityId) -> &T {
        self.get(id).expect("internal entity invariant")
    }
}
impl<T> std::ops::IndexMut<EntityId> for Pool<T> {
    fn index_mut(&mut self, id: EntityId) -> &mut T {
        self.get_mut(id).expect("internal entity invariant")
    }
}

#[cfg(test)]
impl<T> Pool<T> {
    pub(crate) fn reverse_rows(&mut self) {
        self.ids.reverse();
        self.values.reverse();
        for (i, id) in self.ids.iter().enumerate() {
            self.slots[id.slot as usize].row = Some(i as u32)
        }
    }
}

impl<T> Pool<T> {
    /// Canonicalize a scratch copy only. The free-list order is logical
    /// state (it determines future handles); physical row order isn't.
    pub(crate) fn canonicalize(&mut self) {
        let mut dst = 0;
        for i in 0..self.slots.len() {
            if let Some(src) = self.slots[i].row {
                let src = src as usize;
                if src != dst {
                    self.ids.swap(src, dst);
                    self.values.swap(src, dst);
                    self.slots[self.ids[src].slot as usize].row = Some(src as u32);
                    self.slots[i].row = Some(dst as u32);
                }
                dst += 1;
            }
        }
    }
}
