import { CONTROL_WARD_POLICY } from '../content/faelights';
import { ORACLE_POLICY as P, trinketScaling } from '../content/trinkets';
import type { World } from './world';
import type { Faction, Unit } from './types';
import { averageChampionLevel, spendTrinket, trinketError } from './trinkets';
import { distance } from './math';
import { finishOracleVisual } from './oracle-presentation';

export function requestOracle(w: World, owner: Unit): string | null {
  const error = trinketError(w, owner, 'oracle');
  if (error) return error;
  const s = w.championState(owner.id)!.trinket;
  finishOracleVisual(s, w.tick, 'recast');
  s.visuals.push({
    startTick: w.tick,
    origin: { x: owner.x, y: owner.y },
    facing: owner.facing,
    stopTick: null,
    endReason: null,
    childAnchor: null,
  });
  spendTrinket(w, s);
  s.cooldownTick = w.tick + P.cooldownTicks;
  s.scan = {
    startTick: w.tick,
    endTick: w.tick + P.durationTicks,
    radius: trinketScaling('oracle', averageChampionLevel(w)).radius,
    pulseStartTick: null,
    nextPulseTick: w.tick,
    echoes: [],
  };
  return null;
}
/** Detection is independent of ordinary terrain sight for Oracle Lens; Control Wards jam Stealth Wards in sight. */
export function wardDetected(w: World, ward: Unit, team: Faction): boolean {
  if (ward.kind !== 'ward' || team === 'neutral' || ward.team === team || !w.alive(ward))
    return false;
  // Control and Farsight wards are visible wards; sweepers/control wards jam Stealth Wards only.
  if (ward.ward?.variant === 'control' || ward.ward?.variant === 'farsight') return false;
  const champs = w.championUnits();
  for (let i = 0; i < champs.length; i++) {
    const owner = champs[i];
    if (owner.kind !== 'champion' || owner.team !== team) continue;
    const scan = w.championStateOf(owner)!.trinket.scan;
    if (scan && scan.endTick > w.tick && distance(owner, ward) <= scan.radius) return true;
  }
  const wards = w.wardUnits();
  for (let i = 0; i < wards.length; i++) {
    const other = wards[i];
    if (
      other.kind === 'ward' &&
      other.team === team &&
      other.ward?.variant === 'control' &&
      other.hp > 0 &&
      distance(other, ward) <= CONTROL_WARD_POLICY.jamRadius &&
      w.battlefield.lineOfSight(other, ward)
    )
      return true;
  }
  return false;
}
export function wardDisabled(w: World, ward: Unit): boolean {
  if (ward.ward?.variant === 'control' || ward.ward?.variant === 'farsight') return false;
  return wardDetected(w, ward, ward.team === 'blue' ? 'red' : 'blue');
}
export function advanceOracles(w: World): void {
  const champs = w.championUnits();
  for (let i = 0; i < champs.length; i++) {
    const owner = champs[i];
    if (owner.kind !== 'champion') continue;
    const scan = w.championStateOf(owner)?.trinket.scan;
    if (!scan || scan.endTick <= w.tick) continue;
    if (scan.nextPulseTick > w.tick) continue;
    scan.pulseStartTick ??= w.tick;
    scan.nextPulseTick = w.tick + P.echoTicks;
    const echoes: typeof scan.echoes = [];
    for (let j = 0; j < champs.length; j++) {
      const u = champs[j];
      if (
        u.kind === 'champion' &&
        u.team !== owner.team &&
        u.hp > 0 &&
        distance(owner, u) <= scan.radius &&
        !w.visible(u, owner.team)
      )
        echoes.push({
          targetId: u.id,
          point: { x: u.x, y: u.y },
          facing: u.facing,
          origin: { x: owner.x, y: owner.y },
          createdTick: w.tick,
          endTick: w.tick + P.echoTicks,
        });
    }
    scan.echoes = echoes;
  }
}
