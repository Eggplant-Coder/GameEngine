import { TRINKETS, trinketScaling, type TrinketKind } from '../content/trinkets';
import { WARD_SOURCE, WARD_POLICY } from '../content/warding-totem';
import { distance } from './math';
import type { TrinketState, Unit } from './types';
import type { World } from './world';
import { finishOracleVisual } from './oracle-presentation';

export function newTrinket(tick = 0): TrinketState {
  const duration = trinketScaling('ward', 1).rechargeTicks;
  return {
    kind: 'ward',
    createdTick: tick,
    charges: WARD_POLICY.initialCharges,
    rechargeStartTick: tick,
    rechargeEndTick: tick + duration,
    rechargeDurationTicks: duration,
    rechargeStartProgress: 0,
    cooldownTick: 0,
    order: null,
    scan: null,
    visuals: [],
  };
}
export function maxTrinketCharges(kind: TrinketKind): number {
  return kind === 'farsight' ? 1 : WARD_SOURCE.maxCharges;
}
export function resetTrinket(s: TrinketState): void {
  s.charges = maxTrinketCharges(s.kind);
  s.rechargeStartTick = s.rechargeEndTick = s.rechargeDurationTicks = null;
  s.rechargeStartProgress = 0;
  s.cooldownTick = 0;
}
export function averageChampionLevel(w: World): number {
  const list = w.championUnits();
  let sum = 0;
  let count = 0;
  for (let i = 0; i < list.length; i++) {
    const u = list[i];
    if (u.kind !== 'champion') continue;
    sum += w.championStateOf(u)!.level;
    count++;
  }
  return sum / Math.max(1, count);
}
export function rechargeProgress(s: TrinketState, tick: number): number {
  return s.rechargeStartTick === null
    ? 0
    : Math.min(
        1,
        s.rechargeStartProgress + Math.max(0, tick - s.rechargeStartTick) / s.rechargeDurationTicks!
      );
}
function startRecharge(w: World, s: TrinketState, tick: number, progress = 0): void {
  const duration = trinketScaling(s.kind, averageChampionLevel(w)).rechargeTicks;
  s.rechargeStartTick = tick;
  s.rechargeDurationTicks = duration;
  s.rechargeStartProgress = progress;
  s.rechargeEndTick = tick + Math.ceil((1 - progress) * duration);
}
export function spendTrinket(w: World, s: TrinketState): void {
  if (s.charges === maxTrinketCharges(s.kind)) startRecharge(w, s, w.tick);
  s.charges--;
}
export function advanceTrinket(w: World, u: Unit, s: TrinketState): void {
  const cap = maxTrinketCharges(s.kind);
  while (s.rechargeEndTick !== null && w.tick >= s.rechargeEndTick) {
    const tick = s.rechargeEndTick;
    s.charges = Math.min(cap, s.charges + 1);
    if (s.charges >= cap) {
      s.rechargeStartTick = s.rechargeEndTick = s.rechargeDurationTicks = null;
      s.rechargeStartProgress = 0;
    } else startRecharge(w, s, tick);
  }
  if (!w.alive(u)) s.order = null;
  if (s.scan && s.scan.endTick <= w.tick) {
    finishOracleVisual(s, s.scan.endTick, 'expired');
    s.scan = null;
  }
  // Cleanup precedes unit combat: a Nexus kill can return before scan sampling.
  if (s.scan) {
    if (s.scan.pulseStartTick === null) s.scan.nextPulseTick = w.tick;
    s.scan.echoes = s.scan.echoes.filter((e) => e.endTick > w.tick);
  }
}
export function trinketError(w: World, u: Unit, kind: TrinketKind): string | null {
  const s = w.championState(u.id)?.trinket;
  if (!s || u.kind !== 'champion') return 'Only champions can use trinkets';
  if (s.kind !== kind) return `${TRINKETS[kind].name} is not equipped`;
  if (w.winner || !w.alive(u)) return 'Cannot use a trinket while dead';
  if (u.stunUntil > w.tick) return 'Cannot use a trinket while stunned';
  if (s.charges === 0) return `${TRINKETS[kind].name} has no charges`;
  if (s.cooldownTick > w.tick) return `${TRINKETS[kind].name} is cooling down`;
  return null;
}
export function trinketSwapError(
  w: World,
  kind: TrinketKind,
  ownerId = w.player.id
): string | null {
  if (w.winner) return 'The game has ended';
  const u = w.unit(ownerId),
    s = w.championState(ownerId)?.trinket;
  const owner = w.championState(ownerId);
  if (!u || u.kind !== 'champion' || !s || !owner) return 'Unknown champion';
  if (!Object.hasOwn(TRINKETS, kind)) return 'Unknown trinket';
  if (s.kind === kind) return `${TRINKETS[kind].name} is already equipped`;
  const minLevel = TRINKETS[kind].minLevel ?? 1;
  if (owner.level < minLevel) return `Requires champion level ${minLevel}`;
  if (w.alive(u) && distance(u, w.battlefield.spawns[u.team]) > 400)
    return 'Return to your fountain to swap trinkets';
  return null;
}
export function swapTrinket(w: World, kind: TrinketKind, ownerId = w.player.id): string | null {
  const error = trinketSwapError(w, kind, ownerId);
  if (error) return error;
  const u = w.unit(ownerId)!,
    s = w.championState(ownerId)!.trinket;
  advanceTrinket(w, u, s);
  const progress = rechargeProgress(s, w.tick);
  if (s.order) w.setOrder(u, { type: 'idle' });
  s.kind = kind;
  s.charges = Math.min(s.charges, maxTrinketCharges(kind));
  s.order = null;
  if (s.charges < maxTrinketCharges(kind)) startRecharge(w, s, w.tick, progress);
  else {
    s.rechargeStartTick = s.rechargeEndTick = s.rechargeDurationTicks = null;
    s.rechargeStartProgress = 0;
  }
  return null;
}
