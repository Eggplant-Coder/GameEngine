//! Public numeric fields of a single authorized TeamFrame. Keep exact identifiers,
//! action clocks, raw XP and event sequence numbers out of these f32 rows.
use super::{Buffer, Output};
use crate::wire::*;
use sim_core::*;

pub(super) fn floats<const N: usize>(b: &mut Buffer, row: [f32; N]) {
    b.reserve(4 * N);
    for v in row {
        b.extend_from_slice(&v.to_le_bytes())
    }
}
fn seconds(ticks: u32) -> f32 {
    (ticks as f64 * TICK_MS as f64 / 1000.) as f32
}
fn side(team: Team, viewer: usize) -> f32 {
    if team == Team::Neutral {
        3.
    } else if team as usize == viewer {
        1.
    } else {
        2.
    }
}
fn unit_fields(u: &UnitView, viewer: usize) -> [f32; UnitF::LEN] {
    use UnitF::*;
    let mut f = [0.; LEN];
    f[X] = u.pos.x as f32;
    f[Y] = u.pos.y as f32;
    f[HP] = u.hp as f32;
    f[MAX_HP] = u.max_hp as f32;
    f[MANA] = u.mana as f32;
    f[MAX_MANA] = u.max_mana as f32;
    f[SHIELD] = u.effects.shield as f32;
    f[MAGIC_SHIELD] = u.effects.magic_shield as f32;
    f[LEVEL] = u.level as f32;
    f[TEAM] = side(u.team, viewer);
    f[KIND] = (u.kind as u32 + 1) as f32;
    f[MONSTER] = u.monster.map_or(0., |m| (m as u32 + 1) as f32);
    f
}
pub(super) fn live(b: &mut Buffer, u: &UnitView, viewer: usize) {
    floats(b, unit_fields(u, viewer))
}
pub(super) fn projectile(b: &mut Buffer, p: &ProjectileView, viewer: usize, kind: u32) {
    use ProjectileF::*;
    let mut f = [0.; LEN];
    f[X] = p.pos.x as f32;
    f[Y] = p.pos.y as f32;
    f[DX] = p.dir.x as f32;
    f[DY] = p.dir.y as f32;
    f[SPEED] = p.speed as f32;
    f[TEAM] = side(p.team, viewer);
    f[KIND] = (kind + 1) as f32;
    floats(b, f)
}
pub(super) fn area(b: &mut Buffer, a: &AreaView, viewer: usize) {
    use AreaF::*;
    let mut f = [0.; LEN];
    f[X] = a.center.x as f32;
    f[Y] = a.center.y as f32;
    f[RADIUS] = a.radius as f32;
    f[TEAM] = side(a.team, viewer);
    floats(b, f)
}

type Hero = [f32; HeroF::LEN];
fn cue(row: &mut Hero, c: Champion, slot: Slot, facing: Option<Point>) {
    use HeroF::*;
    let slot = slot as usize + 1;
    row[CAST_SLOT] = slot as f32;
    // Spell 0 in a kit is the passive. The public cue never contains the aim
    // point, target ID, windup start, remaining ticks or completion time.
    let spell = &shared_rules().kits[c as usize].spells[slot];
    let stat = |k: &str| {
        spell
            .stats
            .get(k)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or_default() as f32
    };
    match (spell.indicator.as_deref(), facing) {
        (Some("ring"), _) => {
            row[INDICATOR] = 1.;
            row[RADIUS] = stat("radius");
            row[INNER_RADIUS] = stat("inner");
        }
        (Some(shape @ ("line" | "cone")), Some(d)) if d.x != 0. || d.y != 0. => {
            row[DIR_X] = d.x as f32;
            row[DIR_Y] = d.y as f32;
            if shape == "line" {
                row[INDICATOR] = 3.;
                row[LENGTH] = stat("range");
                row[WIDTH] = 2. * stat("radius");
            } else {
                row[INDICATOR] = 2.;
                row[RADIUS] = stat("radius");
                row[ANGLE_DEG] = stat("angle");
            }
        }
        _ => {}
    }
}
pub(super) fn relative(seat: usize, viewer: usize) -> usize {
    (seat + viewer * 5) % SEATS
}
pub(super) fn heroes(
    out: &mut Output,
    frame: &Frame,
    viewer: usize,
    actors: &[Option<&UnitView>; SEATS],
) {
    use HeroF::*;
    let mut rows = [[0.; LEN]; SEATS];
    for (seat, tab) in frame.tab.iter().enumerate() {
        let j = relative(seat, viewer);
        let row = &mut rows[j];
        let score = frame.scoreboard[seat];
        row[KILLS] = score.kills as f32;
        row[DEATHS] = score.deaths as f32;
        row[ASSISTS] = score.assists as f32;
        row[CS] = score.cs as f32;
        row[DEAD] = u8::from(score.dead) as f32;
        row[RESPAWN_SECONDS] = score.respawn_seconds as f32;
        row[LEVEL] = score.level as f32;
        row[AGE_SECONDS] = if j < 5 { 0. } else { -1. };
        row[TEAM] = if j < 5 { 1. } else { 2. };
        row[CHAMPION] = tab.champion.map_or(0., |c| (c as u32 + 1) as f32);
        row[ITEM_0..=ITEM_5].copy_from_slice(&tab.items.map(f32::from));
        if j < 5 {
            out[ALLY_R_READY].push(((frame.ally_ultimate_ready >> seat) & 1) as u8);
        }
        if let Some(u) = actors[seat].filter(|u| u.hp as f32 > 0.) {
            row[..UnitF::LEN].copy_from_slice(&unit_fields(u, viewer));
            row[VISIBLE] = 1.;
            row[AGE_SECONDS] = 0.;
            if let (Some(c), Some(p)) = (u.champion, u.cast_pose) {
                cue(row, c, p.slot, p.facing);
            }
        }
    }
    // Only team-authorized snapshots. Historical casts must never enter
    // the live actor/target lookup or the legacy current cast_slot projection.
    for g in &frame.history {
        let j = relative(g.seat as usize, viewer);
        let row = &mut rows[j];
        debug_assert!(j >= 5 && row[VISIBLE] == 0.);
        row[X] = g.pos.x as f32;
        row[Y] = g.pos.y as f32;
        row[HP] = g.hp as f32;
        row[MAX_HP] = g.max_hp as f32;
        row[MANA] = g.mana as f32;
        row[MAX_MANA] = g.max_mana as f32;
        row[SHIELD] = g.shield as f32;
        row[MAGIC_SHIELD] = g.magic_shield as f32;
        row[KIND] = (Kind::Hero as u32 + 1) as f32;
        if let (Some(c), Some(p)) = (frame.tab[g.seat as usize].champion, g.cast) {
            cue(row, c, p.slot, p.facing);
        }
        row[AGE_SECONDS] = seconds(frame.tick.saturating_sub(g.tick));
    }
    for row in rows {
        floats(&mut out[HEROES], row)
    }
}

fn target(actor: &UnitView, u: &HeroView, frame: &Frame) -> Option<[f32; TargetF::LEN]> {
    use TargetF::*;
    if u.hp as f32 <= 0. {
        return None;
    }
    let (id, source) = match (actor.target, u.order) {
        (Some(id), _) => (id, 1.),
        (_, Order::Attack(id)) => (id, 2.),
        _ => return None,
    };
    let v = frame
        .units
        .iter()
        .find(|v| v.id == id && v.hp as f32 > 0. && v.attackable)?;
    let mut f = [0.; LEN];
    f[X] = v.pos.x as f32;
    f[Y] = v.pos.y as f32;
    f[HP] = v.hp as f32;
    f[MAX_HP] = v.max_hp as f32;
    f[SOURCE] = source;
    f[KIND] = (v.kind as u32 + 1) as f32;
    f[CHAMPION] = v.champion.map_or(0., |c| (c as u32 + 1) as f32);
    f[MONSTER] = v.monster.map_or(0., |m| (m as u32 + 1) as f32);
    Some(f)
}
pub(super) fn player(out: &mut Output, seat: usize, actor: &UnitView, u: &HeroView, frame: &Frame) {
    use SelfF::*;
    let remaining = |until: u32| seconds(until.saturating_sub(frame.tick));
    let mut f = [0.; LEN];
    f[X] = u.pos.x as f32;
    f[Y] = u.pos.y as f32;
    f[HP] = u.hp as f32;
    f[MAX_HP] = u.max_hp as f32;
    f[MANA] = u.mana as f32;
    f[MAX_MANA] = u.max_mana as f32;
    f[GOLD] = u.gold as f32;
    f[AD] = u.ad as f32;
    f[BONUS_AD] = u.bonus_ad as f32;
    f[AP] = u.ap as f32;
    f[ARMOR] = u.armor as f32;
    f[MR] = u.mr as f32;
    f[ATTACK_SPEED] = u.attack_speed as f32;
    f[ATTACK_RANGE] = u.range as f32;
    f[MS] = u.ms as f32;
    f[CRIT] = u.crit as f32;
    f[CHAMPION] = actor.champion.map_or(0., |c| (c as u32 + 1) as f32);
    f[LEVEL] = u.level as f32;
    f[KILLS] = u.kills as f32;
    f[DEATHS] = u.deaths as f32;
    f[ASSISTS] = u.assists as f32;
    f[CS] = u.cs as f32;
    let need = u.next_level_xp as f32;
    f[XP_PERCENT] = if need > 0. {
        (100. * (u.xp as f32 as f64) / need as f64).clamp(0., 100.) as f32
    } else {
        100.
    };
    f[SKILL_POINTS] = u.skill_points as f32;
    f[WARDS] = u.wards as f32;
    f[RESPAWN_SECONDS] = remaining(u.respawn);
    f[RECALL_SECONDS] = remaining(u.recall_until);
    f[WARD_COOLDOWN] = remaining(u.ward_ready);
    floats(&mut out[SELF_STATE], f);
    for (rank, at) in u.rank.into_iter().zip(u.ready) {
        let mut row = [0.; SkillF::LEN];
        row[SkillF::RANK] = rank as f32;
        row[SkillF::COOLDOWN] = remaining(at);
        floats(&mut out[SKILLS], row);
    }
    for (item, at) in u.items.into_iter().zip(u.item_ready) {
        let mut row = [0.; ItemF::LEN];
        row[ItemF::ITEM] = item as f32;
        row[ItemF::COOLDOWN] = remaining(at);
        floats(&mut out[INVENTORY], row);
    }
    let flash = (1., u.flash_ready);
    let pair = if seat_role(seat) == Role::Jungle {
        [(3., u.smite_ready), flash]
    } else {
        [flash, (2., u.heal_ready)]
    };
    for (name, at) in pair {
        let mut row = [0.; SummonerF::LEN];
        row[SummonerF::NAME] = name;
        row[SummonerF::COOLDOWN] = remaining(at);
        if name == 3. {
            row[SummonerF::CHARGES] = u.smites as f32;
            row[SummonerF::CHARGES_KNOWN] = 1.;
        }
        floats(&mut out[SUMMONERS], row);
    }
    let t = target(actor, u, frame);
    out[ATTACK_TARGET_MASK].push(t.is_some() as u8);
    floats(&mut out[ATTACK_TARGET], t.unwrap_or([0.; TargetF::LEN]));
}
