import type { MobilePose } from '../render/mobile-pose';
export interface PoseLayer {
  clip: string;
  time: number;
  rate: number;
  loop: boolean;
  unclampedTime: number;
  weight: number;
}
export interface AnimationTimeline {
  tick: number;
  primary: MobilePose;
  transition: { startTick: number; outgoing: PoseLayer[] } | null;
}
/** Owned snapshot of the known timeline schema. Primary poses and outgoing
 * layers contain scalar fields; every mutable object/array remains independent.
 * Keep source property order and numbers without serialization or quantization. */
export function cloneAnimationTimeline(state: AnimationTimeline | null): AnimationTimeline | null {
  if (state === null) return null;
  return {
    ...state,
    primary: { ...state.primary },
    transition: state.transition
      ? { ...state.transition, outgoing: state.transition.outgoing.map((layer) => ({ ...layer })) }
      : null,
  };
}
export const ANIMATION_FADE_TICKS = 0.08 * 60;
function timeAt(
  layer: Pick<PoseLayer, 'time' | 'rate' | 'loop' | 'unclampedTime' | 'clip'>,
  seconds: number,
  durations: Readonly<Record<string, number>>
) {
  const duration = durations[layer.clip];
  const time = Math.max(0, layer.unclampedTime + seconds * layer.rate);
  return {
    time: layer.loop && duration > 0 ? time % duration : Math.min(time, duration),
    unclampedTime: time,
  };
}
/** Explicit normal-blend layers. The remainder below unit weight is rest pose,
 * matching Three's normal animation blending. This is the local 80 ms policy,
 * not a reconstruction of the native animation graph's transitions.
 */
export function animationLayers(
  state: AnimationTimeline,
  at: number,
  durations: Readonly<Record<string, number>>
): PoseLayer[] {
  const transition = state.transition;
  const share = transition
    ? Math.max(0, Math.min(1, (at - transition.startTick) / ANIMATION_FADE_TICKS))
    : 1;
  const layers: PoseLayer[] = [];
  if (share > 0)
    layers.push({
      ...state.primary,
      ...timeAt(state.primary, (at - state.tick) / 60, durations),
      weight: share,
    });
  if (transition && share < 1)
    for (const layer of transition.outgoing) {
      const weight = layer.weight * (1 - share);
      if (weight > 0)
        layers.push({
          ...layer,
          ...timeAt(layer, (at - transition.startTick) / 60, durations),
          weight,
        });
    }
  return layers;
}
export function advanceAnimationTimeline(
  previous: AnimationTimeline | null,
  primary: MobilePose,
  tick: number,
  durations: Readonly<Record<string, number>>
): AnimationTimeline {
  let transition = previous?.transition ?? null;
  if (!previous || primary.cut) transition = null;
  else if (previous.primary.clip !== primary.clip) {
    transition = {
      startTick: tick,
      outgoing: animationLayers(previous, tick, durations)
        .filter((layer) => layer.clip !== primary.clip && layer.weight > 1e-8)
        .map(({ clip, time, rate, loop, unclampedTime, weight }) => ({
          clip,
          time,
          rate,
          loop,
          unclampedTime,
          weight,
        })),
    };
  } else if (transition && tick - 1 >= transition.startTick + ANIMATION_FADE_TICKS)
    transition = null;
  return { tick, primary, transition };
}

/** Mutates `previous` in place when available; caller must supply a detached `nextPrimary`
 * (e.g. a scratch pose) and every external consumer must clone via `cloneAnimationTimeline`. */
export function advanceAnimationTimelineInPlace(
  previous: AnimationTimeline | null,
  nextPrimary: MobilePose,
  tick: number,
  durations: Readonly<Record<string, number>>
): AnimationTimeline {
  if (!previous) {
    return {
      tick,
      primary: {
        kind: nextPrimary.kind,
        clip: nextPrimary.clip,
        time: nextPrimary.time,
        rate: nextPrimary.rate,
        loop: nextPrimary.loop,
        unclampedTime: nextPrimary.unclampedTime,
        cut: nextPrimary.cut,
        settled: nextPrimary.settled,
      },
      transition: null,
    };
  }
  const prevPrimary = previous.primary;
  if (nextPrimary.cut) {
    previous.transition = null;
  } else if (prevPrimary.clip !== nextPrimary.clip) {
    const transition = previous.transition;
    const share = transition
      ? Math.max(0, Math.min(1, (tick - transition.startTick) / ANIMATION_FADE_TICKS))
      : 1;
    const outgoing: PoseLayer[] = [];
    if (share > 1e-8) {
      const duration = durations[prevPrimary.clip];
      const unclamped = Math.max(
        0,
        prevPrimary.unclampedTime + ((tick - previous.tick) / 60) * prevPrimary.rate
      );
      outgoing.push({
        clip: prevPrimary.clip,
        time: prevPrimary.loop && duration > 0 ? unclamped % duration : Math.min(unclamped, duration),
        rate: prevPrimary.rate,
        loop: prevPrimary.loop,
        unclampedTime: unclamped,
        weight: share,
      });
    }
    if (transition && share < 1) {
      const rem = 1 - share;
      const dt = (tick - transition.startTick) / 60;
      const prevOut = transition.outgoing;
      for (let i = 0; i < prevOut.length; i++) {
        const layer = prevOut[i];
        if (layer.clip === nextPrimary.clip) continue;
        const weight = layer.weight * rem;
        if (weight > 1e-8) {
          const duration = durations[layer.clip];
          const unclamped = Math.max(0, layer.unclampedTime + dt * layer.rate);
          outgoing.push({
            clip: layer.clip,
            time: layer.loop && duration > 0 ? unclamped % duration : Math.min(unclamped, duration),
            rate: layer.rate,
            loop: layer.loop,
            unclampedTime: unclamped,
            weight,
          });
        }
      }
    }
    previous.transition = { startTick: tick, outgoing };
  } else if (previous.transition && tick - 1 >= previous.transition.startTick + ANIMATION_FADE_TICKS) {
    previous.transition = null;
  }
  previous.tick = tick;
  prevPrimary.kind = nextPrimary.kind;
  prevPrimary.clip = nextPrimary.clip;
  prevPrimary.time = nextPrimary.time;
  prevPrimary.rate = nextPrimary.rate;
  prevPrimary.loop = nextPrimary.loop;
  prevPrimary.unclampedTime = nextPrimary.unclampedTime;
  prevPrimary.cut = nextPrimary.cut;
  prevPrimary.settled = nextPrimary.settled;
  return previous;
}

function invalidLayer(
  layer: Pick<PoseLayer, 'clip' | 'time' | 'loop' | 'unclampedTime'>,
  durations: Readonly<Record<string, number>>
): boolean {
  if (!Object.hasOwn(durations, layer.clip)) return true;
  const duration = durations[layer.clip];
  if (layer.time > duration + 1e-7) return true;
  const mappedTime =
    layer.loop && duration > 0
      ? layer.unclampedTime % duration
      : Math.min(layer.unclampedTime, duration);
  return Math.abs(layer.time - mappedTime) > 1e-7;
}

export function validAnimationTimeline(
  timeline: AnimationTimeline | null,
  durations: Readonly<Record<string, number>> | undefined,
  at: number
): boolean {
  if (!!durations !== !!timeline) return false;
  if (!timeline || !durations) return true;
  if (timeline.tick > at) return false;
  if (invalidLayer(timeline.primary, durations)) return false;
  const transition = timeline.transition;
  if (!transition) return true;
  if (
    timeline.primary.cut ||
    transition.startTick > timeline.tick ||
    timeline.tick - 1 >= transition.startTick + ANIMATION_FADE_TICKS
  )
    return false;
  const outgoing = transition.outgoing;
  const primaryClip = timeline.primary.clip;
  let weightSum = 0;
  for (let i = 0; i < outgoing.length; i++) {
    const layer = outgoing[i];
    if (layer.clip === primaryClip || invalidLayer(layer, durations)) return false;
    for (let j = 0; j < i; j++) if (outgoing[j].clip === layer.clip) return false;
    weightSum += layer.weight;
  }
  return weightSum <= 1 + 1e-7;
}
