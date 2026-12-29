//! Local manual probes, separate from CommandKind, controller batches and tapes.
use super::*;

#[derive(Deserialize)]
pub(super) enum PracticeAction {
    LevelUp,
    Gold,
    Teleport(Point),
}

pub(super) fn apply(w: &mut World, seat: u8, action: PracticeAction) -> Result<Value, Reject> {
    if w.winner().is_some() || w.truncated() {
        return Err(Reject::Terminal);
    }
    let i = usize::from(seat);
    let hero = w.s.heroes.get(i).ok_or(Reject::BadSeat)?;
    let id = hero.id;
    let u = &w.s.units[id];
    if !u.alive() {
        return Err(Reject::Dead);
    }
    match action {
        PracticeAction::Gold => w.grant(i, 1000., 0.),
        PracticeAction::LevelUp => {
            if hero.level >= 18 {
                return Err(Reject::Unavailable);
            }
            let r = &w.rules.general;
            let need = r.xp_start + f64::from(hero.level - 1) * r.xp_step;
            let mut xp = need - hero.xp;
            if xp + hero.xp < need {
                xp = xp.next_up();
            }
            w.grant(i, 0., xp);
        }
        PracticeAction::Teleport(p) => {
            if !p.valid() {
                return Err(Reject::InvalidPoint);
            }
            if hero.cast.is_some()
                || hero.runtime.phase.is_some()
                || hero.runtime.dash.is_some()
                || hero.runtime.alpha.is_some()
                || u.pushed.is_some()
            {
                return Err(Reject::Disabled);
            }
            let end = rift().reachable(p, u.path_radius, u.team);
            if !rift().walkable(end, u.path_radius, u.team) {
                return Err(Reject::InvalidPoint);
            }
            let actor = &mut w.s.units[id];
            actor.pos = end;
            actor.previous = end;
            actor.path = Default::default();
            actor.order = Order::Idle;
            actor.swing = None;
            w.s.heroes[i].recall_until = 0;
            w.rebuild_index();
        }
    }
    w.record_sight();
    let h = &w.s.heroes[i];
    Ok(json!({"seat":seat,"level":h.level,"gold":h.gold,"pos":w.s.units[id].pos}))
}
