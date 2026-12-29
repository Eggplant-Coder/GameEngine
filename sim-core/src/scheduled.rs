//! One-shot work that has no other lifetime owner. An action is admitted only
//! on its producer's tick and is due strictly later. This bounds deduplication
//! to pending work: even after restoring, a consumed action cannot be re-posted.
use crate::{
    combat::Impact,
    hit_history::Window,
    resolution::{Applied, DamageCause},
    state::{Payload, Shot, State},
    *,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ActionId {
    // The original damage event is unique within this World. Slot 0 is
    // reserved for execute. Each selected orb has its own positive slot.
    Hit {
        event: u64,
        slot: u16,
    },
    // A unit can release at most one basic swing on a given tick.
    Arrow {
        owner: EntityId,
        tick: u32,
        index: u32,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum DelayedDamage {
    Echo {
        index: u8,
        school: School,
        amount: f64,
    },
    Execute,
}
impl DelayedDamage {
    fn slot(self) -> u16 {
        match self {
            Self::Execute => 0,
            Self::Echo { index, .. } => 1 + u16::from(index),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct PendingHit {
    owner: EntityId,
    owner_life: u32,
    target: EntityId,
    life: u32,
    cause: DamageCause,
    damage: DelayedDamage,
}

// The enum tag stores the delivery phase. No invalid phase/payload pairs.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Operation {
    BeforeHits(PendingHit),
    AfterBasic { index: u32, shot: Shot },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ScheduledAction {
    created: u32,
    pub due: u32,
    operation: Operation,
}
impl ScheduledAction {
    // The identity is derived from immutable, serialized producer fields.
    // There is no second counter to regenerate when loading a checkpoint.
    pub fn id(&self) -> ActionId {
        match &self.operation {
            Operation::BeforeHits(h) => ActionId::Hit {
                event: h.cause.parent,
                slot: h.damage.slot(),
            },
            Operation::AfterBasic { index, shot } => ActionId::Arrow {
                owner: shot.owner,
                tick: self.created,
                index: *index,
            },
        }
    }
    fn valid(&self, s: &State, r: &Rules) -> bool {
        if self.created > s.tick || self.due < s.tick || self.due <= self.created {
            return false;
        }
        // A dead or recycled target is a valid pending reference. Never let
        // a snapshot refer to a generation or life that hasn't existed yet.
        let known = |id, life| {
            s.units.known_generation(id)
                && life > 0
                && s.units.get(id).is_none_or(|u| life <= u.life)
        };
        let delay = match &self.operation {
            Operation::BeforeHits(h) => {
                if !(1..=s.event_serial).contains(&h.cause.parent)
                    || (self.created < s.tick) != (h.cause.parent <= s.closed_event)
                    || !(1..=h.cause.parent).contains(&h.cause.root)
                    || !(1..=dispatch::Budget::default().max_depth).contains(&h.cause.depth)
                    || !known(h.owner, h.owner_life)
                    || !known(h.target, h.life)
                {
                    return false;
                }
                match h.damage {
                    DelayedDamage::Execute => ms(millis(r.objectives.elder_delay)),
                    DelayedDamage::Echo {
                        index,
                        school,
                        amount,
                    } => {
                        let rule = r.items[&6655].effect(Trigger::OnAbilityDamage);
                        let BasicEffect::Bounce { delay_ms, .. } = rule.basic_effects[1] else {
                            return false;
                        };
                        if index >= rule.threshold()
                            || !amount.is_finite()
                            || amount < 0.
                            || school != rule.damage_school()
                        {
                            return false;
                        }
                        ms(delay_ms)
                    }
                }
            }
            Operation::AfterBasic { index, shot } => {
                let Payload::Flurry {
                    first: false,
                    target,
                    life,
                    ..
                } = shot.kind
                else {
                    return false;
                };
                if *index == 0
                    || *index >= r.spell(Champion::Ashe, Slot::Q).unwrap().stat("arrows", 1) as u32
                    || !s.units.known_generation(shot.owner)
                    || !known(target, life)
                    || !shot.pos.valid()
                    || !shot.dir.valid()
                    || !shot.speed.is_finite()
                    || shot.speed <= 0.
                    || !shot.damage.is_finite()
                    || shot.damage < 0.
                    || shot.radius != 0.
                    || shot.left != 0.
                {
                    return false;
                }
                arrow_delay(*index)
            }
        };
        self.created.checked_add(delay) == Some(self.due)
    }
}

// Quantize each 1/15 second offset from the original release, never from
// the previous arrow's rounded tick.
fn arrow_delay(index: u32) -> u32 {
    at(index as f64 / 15.)
}

impl State {
    pub(crate) fn valid_schedule(&self, r: &Rules) -> bool {
        let mut ids = std::collections::BTreeSet::new();
        self.closed_event <= self.event_serial
            && self.scheduled.iter().map(|a| a.created).is_sorted()
            && self
                .scheduled
                .iter()
                .all(|a| a.valid(self, r) && ids.insert(a.id()))
    }
}

impl World {
    pub(crate) fn post_action(&mut self, action: ScheduledAction) -> bool {
        let t = self.tick();
        if action.created != t || action.due <= t {
            return false;
        }
        let id = action.id();
        if self
            .s
            .scheduled
            .iter()
            .rev()
            .take_while(|v| v.created == t)
            .any(|v| v.id() == id)
        {
            return false;
        }
        let (root, depth) = match &action.operation {
            Operation::BeforeHits(h) => {
                if h.cause.parent <= self.s.closed_event || h.cause.parent > self.s.event_serial {
                    return false;
                }
                (h.cause.root, h.cause.depth)
            }
            Operation::AfterBasic { .. } => (0, 0),
        };
        if self.dispatch.account(root, depth, t, None, None).is_err() {
            return false;
        }
        self.s.scheduled.push(action);
        true
    }

    pub(crate) fn schedule_damage(
        &mut self,
        e: &Applied,
        owner: EntityId,
        target: EntityId,
        delay_ms: u32,
        damage: DelayedDamage,
    ) {
        let t = self.tick();
        let cause = DamageCause {
            root: e.root_event_id,
            parent: e.event_id,
            depth: e.depth.saturating_add(1),
        };
        self.post_action(ScheduledAction {
            created: t,
            due: t + ms(delay_ms),
            operation: Operation::BeforeHits(PendingHit {
                owner,
                owner_life: self.s.units[owner].life,
                target,
                life: self.s.units[target].life,
                cause,
                damage,
            }),
        });
    }
    pub(crate) fn scheduled_hits(&mut self, hits: &mut Vec<Impact>) {
        let t = self.tick();
        let units = &self.s.units;
        self.s.scheduled.retain(|a| {
            let Operation::BeforeHits(h) = &a.operation else {
                return true;
            };
            if t < a.due {
                return true;
            }
            if units.get(h.owner).is_none() {
                return false;
            }
            let Some(v) = units
                .get(h.target)
                .filter(|u| u.alive() && u.life == h.life)
            else {
                return false;
            };
            let (amount, school) = match h.damage {
                DelayedDamage::Echo { amount, school, .. } => (amount, school.into()),
                DelayedDamage::Execute => (
                    v.max_hp + v.shield + v.stone + v.overheal + 1.,
                    DamageType::True,
                ),
            };
            let mut hit = Impact::spell(h.owner, h.target, amount, school);
            hit.tag = AttackTag::Periodic;
            hit.window = Some(Window::Scheduled {
                event: h.cause.parent,
                slot: h.damage.slot(),
            });
            hit.cast_life = Some(h.owner_life);
            hit.cause = Some(h.cause);
            hits.push(hit);
            false
        });
    }
    pub(crate) fn schedule_arrow(&mut self, index: u32, shot: Shot) {
        let t = self.tick();
        self.post_action(ScheduledAction {
            created: t,
            due: t + arrow_delay(index),
            operation: Operation::AfterBasic { index, shot },
        });
    }
    pub(crate) fn launch_scheduled_arrows(&mut self) {
        let t = self.tick();
        self.s.scheduled.retain(|a| {
            let Operation::AfterBasic { shot, .. } = &a.operation else {
                return true;
            };
            if t < a.due {
                return true;
            }
            if self.dispatch.account(0, 0, t, None, None).is_ok() {
                self.s.shots.push(shot.clone());
            }
            false
        });
    }
}
