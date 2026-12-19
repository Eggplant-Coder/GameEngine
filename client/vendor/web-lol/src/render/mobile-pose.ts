import { masterYiAttackKind, masterYiAttackClip } from '../simulation/masteryi-attack-kind';
import { MASTER_YI_COMBAT_POLICY } from '../content/masteryi-combat-policy';
import { MASTER_YI_PASSIVE } from '../content/masteryi-passive';
import { MASTER_YI_W } from '../content/masteryi-w';
import { leonaAttackAnimation } from '../content/leona-presentation';
import { AHRI_COMBAT_POLICY } from '../content/ahri-combat-policy';
import { LEONA_COMBAT_POLICY } from '../content/leona-combat-policy';
import { garenAttackAnimation } from '../content/garen-attack-animation';
import { recallAnimationPose } from './recall-animation';
import { SCUTTLER_POLICY } from '../content/scuttler-policy';
import { MONSTERS } from '../content/monsters';
import type { ChampionState, Unit } from '../simulation/types';
import { castAnimationName } from '../content/cast-animation';
import { RECALL_DURATION_TICKS, TICK_RATE } from '../content/rules';
import { luxAttackAnimation } from '../content/lux-attack-animation';
import { ASHE_Q } from '../content/ashe-q';
import { GAREN_Q } from '../content/garen-q';
import { GAREN_E } from '../content/garen-e';
import { GAREN_R_ANIMATION_CONTACT, GAREN_R_WINDUP_TICKS } from '../content/garen-r-policy';

export interface MobilePose {
  kind: 'spawn' | 'cast' | 'recall' | 'attack' | 'run' | 'idle' | 'death';
  clip: string;
  time: number;
  rate: number;
  loop: boolean;
  /** Elapsed clip-local seconds before looping or endpoint clamping. */
  unclampedTime: number;
  /** Cast/recall enter directly; other modes retain the current 80 ms fade. */
  cut: boolean;
  settled: boolean;
}
function clipDuration(durations: Readonly<Record<string, number>>, name: string): number {
  const value = durations[name];
  if (!Number.isFinite(value) || value < 0) throw new Error(`Missing mobile pose clip: ${name}`);
  return value;
}

function writePose(
  out: MobilePose | undefined,
  kind: MobilePose['kind'],
  clip: string,
  time: number,
  rate: number,
  loop: boolean,
  unclampedTime: number,
  cut: boolean,
  settled: boolean
): MobilePose {
  if (out) {
    out.kind = kind;
    out.clip = clip;
    out.time = time;
    out.rate = rate;
    out.loop = loop;
    out.unclampedTime = unclampedTime;
    out.cut = cut;
    out.settled = settled;
    return out;
  }
  return { kind, clip, time, rate, loop, unclampedTime, cut, settled };
}

function fixedPose(
  unit: Unit,
  durations: Readonly<Record<string, number>>,
  kind: MobilePose['kind'],
  clip: string,
  time: number,
  cut = false,
  rate = 1,
  out?: MobilePose
): MobilePose {
  const clamped = time > 0 ? time : 0;
  const length = clipDuration(durations, clip);
  return writePose(
    out,
    kind,
    clip,
    clamped < length ? clamped : length,
    rate,
    false,
    clamped,
    cut || (unit.kind === 'monster' && unit.animationTimeline?.primary.kind === 'spawn'),
    cut || time >= 0.08
  );
}

/** Pure selection of the current adapter's primary mobile-unit pose. Explicit
 * clip durations come from the loaded reference model. Transition mixtures are
 * separate: this describes the primary action, not the whole blended skeleton.
 */
export function mobilePose(
  unit: Unit,
  state: ChampionState | undefined,
  tick: number,
  alpha: number,
  durations: Readonly<Record<string, number>>,
  terminalAge = 0,
  movementSample?: boolean,
  out?: MobilePose
): MobilePose {
  const at = tick - 1 + alpha;
  const scuttler = unit.kind === 'monster' && unit.monster.species === 'scuttler';
  if (scuttler && unit.deadAt !== null)
    return fixedPose(unit, durations, 'death', 'hide', 0, true, 1, out);
  if (scuttler && unit.monster!.spawn) {
    const age = at - unit.monster!.spawn.startTick;
    return age < SCUTTLER_POLICY.hiddenTicks
      ? fixedPose(unit, durations, 'spawn', 'hide', 0, true, 1, out)
      : fixedPose(
          unit,
          durations,
          'spawn',
          'spawn',
          (age - SCUTTLER_POLICY.hiddenTicks) / TICK_RATE,
          true,
          1,
          out
        );
  }
  if (unit.deadAt !== null)
    return fixedPose(
      unit,
      durations,
      'death',
      'death',
      Math.max(0, (at - unit.deadAt) / TICK_RATE) + terminalAge,
      false,
      1,
      out
    );
  if (unit.kind === 'monster' && unit.monster.spawn)
    return fixedPose(
      unit,
      durations,
      'spawn',
      unit.monster.spawn.clip,
      (at - unit.monster.spawn.startTick) / TICK_RATE,
      true,
      1,
      out
    );
  const leonaCycle = unit.champion === 'leona' ? unit.attackCycle : null;
  const meditate = unit.champion === 'masteryi' ? state?.meditate : null;
  if (meditate && meditate.stopTick === null && tick < meditate.endTick) {
    const clip = MASTER_YI_W.preparedLoopClip;
    const time = Math.max(0, (at - meditate.startTick) / TICK_RATE);
    const length = clipDuration(durations, clip);
    return writePose(out, 'cast', clip, time % length, 1, true, time, true, true);
  }
  // The fixed-step updater already measured this endpoint. Other callers keep
  // the same full-precision distance calculation; no pose/time is approximated.
  const moving =
    movementSample ?? Math.hypot(unit.x - unit.previous.x, unit.y - unit.previous.y) > 0.01;
  if (
    leonaCycle?.leonaQReleaseTick !== undefined &&
    tick < leonaCycle.endTick &&
    (!moving || unit.releaseTick !== null)
  ) {
    const clip = 'spell1',
      contact = LEONA_COMBAT_POLICY.daybreakWindupTicks / TICK_RATE;
    const windup = (leonaCycle.leonaQReleaseTick - leonaCycle.startTick) / TICK_RATE;
    const recovery = (leonaCycle.endTick - leonaCycle.leonaQReleaseTick) / TICK_RATE;
    const age = Math.max(0, (at - leonaCycle.startTick) / TICK_RATE);
    const rate =
      age < windup ? contact / windup : (clipDuration(durations, clip) - contact) / recovery;
    return fixedPose(
      unit,
      durations,
      'attack',
      clip,
      age < windup ? age * rate : contact + (age - windup) * rate,
      false,
      rate,
      out
    );
  }
  if (state?.garenE) {
    const spin = state.garenE,
      clip = GAREN_E.animationClip;
    const length = clipDuration(durations, clip);
    const rate = ((length / GAREN_E.durationSeconds) * spin.strikes) / GAREN_E.baseStrikes;
    const time = Math.max(0, (at - spin.startTick) / TICK_RATE) * rate;
    return writePose(out, 'cast', clip, time % length, rate, true, time, true, true);
  }
  const cast = state?.castAnimation;
  if (cast) {
    const clip = castAnimationName(unit.champion, cast.ability),
      age = Math.max(0, (at - cast.startTick) / TICK_RATE);
    if (unit.champion === 'garen' && cast.ability === 'r') {
      const windup = GAREN_R_WINDUP_TICKS / TICK_RATE;
      const rate = age < windup ? GAREN_R_ANIMATION_CONTACT / windup : 1;
      const time = age < windup ? age * rate : GAREN_R_ANIMATION_CONTACT + age - windup;
      if (time < clipDuration(durations, clip))
        return fixedPose(unit, durations, 'cast', clip, time, true, rate, out);
    } else if (age < clipDuration(durations, clip))
      return fixedPose(unit, durations, 'cast', clip, age, true, 1, out);
  }
  if (unit.champion === 'leona' && state?.leonaDash)
    return fixedPose(
      unit,
      durations,
      'cast',
      'spell3',
      (at - state.leonaDash.castTick) / TICK_RATE,
      true,
      1,
      out
    );
  if (state?.recallEnd != null) {
    const age = Math.max(0, (at - (state.recallEnd - RECALL_DURATION_TICKS)) / TICK_RATE);
    const pose = recallAnimationPose(unit.champion, age, durations);
    return fixedPose(unit, durations, 'recall', pose.clip, pose.unclampedTime, true, 1, out);
  }

  const cycle = unit.attackCycle;
  const secondary = unit.champion === 'masteryi' ? state?.doubleStrike?.strike : null;
  if (!moving && secondary && secondary.poseStopTick === null && tick < secondary.endTick) {
    const clip = MASTER_YI_PASSIVE.defaultPoseClip;
    const rate = clipDuration(durations, clip) / ((secondary.endTick - secondary.startTick) / TICK_RATE);
    return fixedPose(
      unit,
      durations,
      'attack',
      clip,
      Math.max(0, (at - secondary.startTick) / TICK_RATE) * rate,
      false,
      rate,
      out
    );
  }
  if (!moving && cycle && tick < cycle.endTick) {
    if (unit.kind === 'monster') {
      if (unit.monster.species === 'scuttler')
        throw new Error('Peaceful Scuttler cannot have an attack cycle');
      const age = Math.max(0, (at - cycle.startTick) / TICK_RATE);
      const windup = unit.windupTicks / TICK_RATE;
      const contact = MONSTERS[unit.monster.species].castFrame / 30;
      const recovery = (cycle.endTick - cycle.startTick) / TICK_RATE - windup;
      const rate =
        age < windup ? contact / windup : (clipDuration(durations, 'attack1') - contact) / recovery;
      const time = age < windup ? age * rate : contact + (age - windup) * rate;
      const pose = fixedPose(unit, durations, 'attack', 'attack1', time, false, rate, out);
      pose.settled = age >= 0.08;
      return pose;
    }
    if (cycle.garenQReleaseTick !== undefined) {
      const clip = 'spell1';
      const contact = GAREN_Q.attackTiming.animationCastFrame / GAREN_Q.attackTiming.animationFps;
      const windup = (cycle.garenQReleaseTick - cycle.startTick) / TICK_RATE;
      const recovery = (cycle.endTick - cycle.garenQReleaseTick) / TICK_RATE;
      const age = Math.max(0, (at - cycle.startTick) / TICK_RATE);
      const rate =
        age < windup ? contact / windup : (clipDuration(durations, clip) - contact) / recovery;
      const time = age < windup ? age * rate : contact + (age - windup) * rate;
      const pose = fixedPose(unit, durations, 'attack', clip, time, false, rate, out);
      pose.settled = age >= 0.08;
      return pose;
    }
    const clip =
      cycle.garenQRank !== undefined
        ? 'spell1'
        : unit.champion === 'leona'
          ? leonaAttackAnimation(unit.id, cycle.startTick, cycle.critical, cycle.leonaEclipse)
          : unit.champion === 'garen'
            ? garenAttackAnimation(unit.id, cycle.startTick, cycle.critical)
            : unit.champion === 'lux'
              ? cycle.critical
                ? 'crit'
                : luxAttackAnimation(unit.id, cycle.startTick)
              : unit.champion === 'masteryi'
                ? masterYiAttackClip(masterYiAttackKind(unit.id, cycle.startTick, cycle.critical))
                : unit.champion === 'ahri'
                  ? cycle.critical
                    ? AHRI_COMBAT_POLICY.criticalClip
                    : AHRI_COMBAT_POLICY.attackClip
                  : cycle.empowered
                    ? ASHE_Q.empoweredAttackAnimation
                    : cycle.critical
                      ? 'crit'
                      : 'attack1';
    const rate = clipDuration(durations, clip) / ((cycle.endTick - cycle.startTick) / TICK_RATE),
      age = Math.max(0, (at - cycle.startTick) / TICK_RATE);
    const pose = fixedPose(unit, durations, 'attack', clip, age * rate, false, rate, out);
    pose.settled = age >= 0.08;
    return pose;
  }
  const clip =
      unit.champion === 'leona' && state?.leonaW
        ? moving
          ? 'spell2_run'
          : 'spell2_idle'
        : unit.champion === 'garen'
          ? moving
            ? 'run_base'
            : 'idle1_base'
          : unit.champion === 'masteryi'
            ? moving
              ? MASTER_YI_COMBAT_POLICY.runClip
              : MASTER_YI_COMBAT_POLICY.idleClip
            : unit.champion === 'ahri'
              ? moving
                ? AHRI_COMBAT_POLICY.runClip
                : AHRI_COMBAT_POLICY.idleClip
              : scuttler && unit.stunUntil > tick
                ? 'stun'
                : moving
                  ? scuttler && unit.monster!.phase === 'engaged'
                    ? 'flee'
                    : 'run'
                  : 'idle1',
    clock = moving ? unit.runClock : unit.idleClock;
  const seconds = clock ? clock.previous + (clock.current - clock.previous) * alpha : 0,
    length = clipDuration(durations, clip);
  return writePose(
    out,
    moving ? 'run' : 'idle',
    clip,
    length > 0 ? seconds % length : 0,
    moving && clock ? (clock.current - clock.previous) * TICK_RATE : 1,
    true,
    seconds,
    unit.kind === 'monster' && unit.animationTimeline?.primary.kind === 'spawn',
    !!clock && (tick - clock.startTick + alpha) / TICK_RATE >= 0.08
  );
}
