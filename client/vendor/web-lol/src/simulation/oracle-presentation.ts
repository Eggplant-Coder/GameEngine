import {
  oracleChildTick,
  oraclePresentationEndTick,
  ORACLE_PRESENTATION,
} from '../content/oracle-presentation';
import type { TrinketState, OracleVisual } from './types';
import type { World } from './world';

export function finishOracleVisual(
  s: TrinketState,
  tick: number,
  reason: NonNullable<OracleVisual['endReason']>
): void {
  const visual = s.visuals.find((v) => v.stopTick === null);
  if (!visual) return;
  visual.stopTick = tick;
  visual.endReason = reason;
  // A canceled first-update birth has no visible particles or child. Coalescing
  // these presentations also makes repeated practice casts in one tick seekable.
  if (tick <= visual.startTick + ORACLE_PRESENTATION.parentFirstBirthTick)
    s.visuals = s.visuals.filter((v) => v !== visual);
}
/** Capture after unit movement/combat, including an early match-ending hit. */
export function advanceOracleVisuals(w: World): void {
  const champs = w.championUnits();
  for (let i = 0; i < champs.length; i++) {
    const owner = champs[i];
    if (owner.kind !== 'champion') continue;
    const s = w.championStateOf(owner)?.trinket;
    if (!s || !s.visuals.length) continue;
    let write = 0;
    for (let j = 0; j < s.visuals.length; j++) {
      const v = s.visuals[j];
      if (v.stopTick === null || w.tick < oraclePresentationEndTick(v.startTick, v.stopTick))
        s.visuals[write++] = v;
    }
    s.visuals.length = write;
    for (let j = 0; j < s.visuals.length; j++) {
      const v = s.visuals[j];
      if (v.stopTick === null || v.childAnchor) continue;
      const child = oracleChildTick(v.startTick, v.stopTick);
      if (child !== null && child <= w.tick)
        v.childAnchor = { point: { x: owner.x, y: owner.y }, facing: owner.facing };
    }
  }
}
