import { MOBILE_CLIP_DURATIONS, type MobileRig } from '../content/mobile-clip-durations';
import {
  STRUCTURE_ANIMATION_PROFILES,
  structureAnimationProfile,
  type StructureRig,
} from '../content/structure-animation';
import { structurePose } from '../render/structure-pose';
import { cloneAnimationTimeline, validAnimationTimeline } from './animation-timeline';
import { isStructureKind, type LuxImpactFrame, type Order, type Team, type Unit } from './types';

export function clonePoseFrame<
  T extends LuxImpactFrame & { audience?: Team[]; areaAudience?: Team[] },
>(frame: T, tick: number = frame.tick): T {
  const copy = { ...frame };
  copy.tick = tick;
  copy.animationTimeline = cloneAnimationTimeline(frame.animationTimeline);
  copy.structurePose = frame.structurePose ? { ...frame.structurePose } : null;
  if (frame.audience) copy.audience = [...frame.audience];
  if (frame.areaAudience) copy.areaAudience = [...frame.areaAudience];
  return copy;
}

export function clonePointFrame<
  T extends { tick: number; audience?: Team[]; point?: { x: number; y: number } },
>(frame: T, tick: number = frame.tick): T {
  const copy = { ...frame };
  copy.tick = tick;
  if (frame.point) copy.point = { x: frame.point.x, y: frame.point.y };
  if (frame.audience) copy.audience = [...frame.audience];
  return copy;
}

export function cloneOrder(order: Order): Order {
  if (order.type === 'idle') return { type: 'idle' };
  if (order.type === 'attack') return { type: 'attack', target: order.target };
  return { type: order.type, point: { x: order.point.x, y: order.point.y } };
}

/** Called again after animation/recall placement to finalize a contact tick. */
export function capturePoseFrame(target: Unit, tick: number): LuxImpactFrame {
  return {
    tick,
    x: target.x,
    y: target.y,
    facing: target.facing,
    animationTimeline: cloneAnimationTimeline(target.animationTimeline),
    structurePose: isStructureKind(target.kind)
      ? structurePose(
          {
            destroyed: target.hp <= 0,
            deathTick: target.deadAt,
            idleStartTick: target.structureIdle!.startTick,
          },
          structureAnimationProfile(target),
          tick,
          1
        )
      : null,
  };
}

/** Historical poses use their own rig/clock, never the live target's later pose. */
export function validPoseFrame(
  frame: LuxImpactFrame,
  rig: string | null,
  attached: boolean
): boolean {
  const durations =
    rig && Object.hasOwn(MOBILE_CLIP_DURATIONS, rig)
      ? MOBILE_CLIP_DURATIONS[rig as MobileRig]
      : undefined;
  const profile =
    rig && Object.hasOwn(STRUCTURE_ANIMATION_PROFILES, rig)
      ? STRUCTURE_ANIMATION_PROFILES[rig as StructureRig]
      : undefined;
  if (
    !validAnimationTimeline(frame.animationTimeline, durations, frame.tick) ||
    (attached && frame.animationTimeline !== null && frame.animationTimeline.tick !== frame.tick) ||
    !!frame.structurePose !== !!profile
  )
    return false;
  if (!profile || !frame.structurePose) return true;
  const p = frame.structurePose;
  if (
    !Object.hasOwn(profile.durations, p.clip) ||
    p.time > profile.durations[p.clip as keyof typeof profile.durations]
  )
    return false;
  if (attached && p.kind !== 'idle') return false;
  if (p.kind === 'idle') return p.clip === 'idle1' && p.loop;
  if (p.kind === 'dead-idle')
    return p.clip === profile.deadIdleClip && p.loop && profile.animateDestruction;
  return (
    p.clip === profile.destroyedClip && !p.loop && (profile.animateDestruction || p.time === 0)
  );
}

export function sameStructurePose(
  a: LuxImpactFrame['structurePose'],
  b: LuxImpactFrame['structurePose']
): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return a.kind === b.kind && a.clip === b.clip && a.time === b.time && a.loop === b.loop;
}

export function sameAnimationTimeline(
  a: LuxImpactFrame['animationTimeline'],
  b: LuxImpactFrame['animationTimeline']
): boolean {
  if (a === b) return true;
  if (!a || !b || a.tick !== b.tick) return false;
  const ap = a.primary;
  const bp = b.primary;
  if (
    ap.kind !== bp.kind ||
    ap.clip !== bp.clip ||
    ap.time !== bp.time ||
    ap.rate !== bp.rate ||
    ap.loop !== bp.loop ||
    ap.unclampedTime !== bp.unclampedTime ||
    ap.cut !== bp.cut ||
    ap.settled !== bp.settled
  )
    return false;
  const at = a.transition;
  const bt = b.transition;
  if (at === bt) return true;
  if (!at || !bt || at.startTick !== bt.startTick) return false;
  const ao = at.outgoing;
  const bo = bt.outgoing;
  if (ao.length !== bo.length) return false;
  for (let i = 0; i < ao.length; i++) {
    const x = ao[i];
    const y = bo[i];
    if (
      x.clip !== y.clip ||
      x.time !== y.time ||
      x.rate !== y.rate ||
      x.loop !== y.loop ||
      x.unclampedTime !== y.unclampedTime ||
      x.weight !== y.weight
    )
      return false;
  }
  return true;
}

export function samePose(a: LuxImpactFrame, b: LuxImpactFrame): boolean {
  return (
    a.x === b.x &&
    a.y === b.y &&
    a.facing === b.facing &&
    sameAnimationTimeline(a.animationTimeline, b.animationTimeline) &&
    sameStructurePose(a.structurePose, b.structurePose)
  );
}
