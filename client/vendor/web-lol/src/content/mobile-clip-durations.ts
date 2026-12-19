import type { Unit } from '../simulation/types';
import durations from './mobile-clip-durations.json';
import { MILESTONE6_CHAMPION_CLIP_DURATIONS } from './milestone6-champions';
import { ORIGINAL_RIG_DURATIONS } from './original-lineup';
import { MONSTERS } from './monsters';
export const MOBILE_CLIP_DURATIONS = {
  ...ORIGINAL_RIG_DURATIONS,
  'sru-baron-base': Object.fromEntries(
    Object.entries(MONSTERS.baron.clips).map(([alias, clip]) => [alias, clip.durationSeconds])
  ),
  'sru-dragon-base': Object.fromEntries(
    Object.entries(MONSTERS['dragon-fire'].clips).map(([alias, clip]) => [
      alias,
      clip.durationSeconds,
    ])
  ),
  'sru-elder-dragon-base': Object.fromEntries(
    Object.entries(MONSTERS['elder-dragon'].clips).map(([alias, clip]) => [
      alias,
      clip.durationSeconds,
    ])
  ),
  'sru-riftherald-base': Object.fromEntries(
    Object.entries(MONSTERS.riftherald.clips).map(([alias, clip]) => [alias, clip.durationSeconds])
  ),
  'sru-voidgrub-base': Object.fromEntries(
    Object.entries(MONSTERS.voidgrub.clips).map(([alias, clip]) => [alias, clip.durationSeconds])
  ),
  'darius-base': MILESTONE6_CHAMPION_CLIP_DURATIONS.darius,
  'vi-base': MILESTONE6_CHAMPION_CLIP_DURATIONS.vi,
  'ezreal-base': MILESTONE6_CHAMPION_CLIP_DURATIONS.ezreal,
  'morgana-base': MILESTONE6_CHAMPION_CLIP_DURATIONS.morgana,
  'sru-crab-base': Object.fromEntries(
    Object.entries(MONSTERS.scuttler.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-krug-base': Object.fromEntries(
    Object.entries(MONSTERS.krug.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-krugmini-base': Object.fromEntries(
    Object.entries(MONSTERS['krug-medium'].clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-krugminimini-base': Object.fromEntries(
    Object.entries(MONSTERS['krug-mini'].clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-razorbeak-base': Object.fromEntries(
    Object.entries(MONSTERS.raptor.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-razorbeakmini-base': Object.fromEntries(
    Object.entries(MONSTERS['raptor-mini'].clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-murkwolf-base': Object.fromEntries(
    Object.entries(MONSTERS.wolf.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-murkwolfmini-base': Object.fromEntries(
    Object.entries(MONSTERS['wolf-mini'].clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  ...durations,
  'sru-gromp-base': Object.fromEntries(
    Object.entries(MONSTERS.gromp.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-blue-base': Object.fromEntries(
    Object.entries(MONSTERS.blue.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
  'sru-red-base': Object.fromEntries(
    Object.entries(MONSTERS.red.clips).map(([a, c]) => [a, c.durationSeconds])
  ),
};
export type MobileRig = keyof typeof MOBILE_CLIP_DURATIONS;
const MOBILE_RIG_BY_KEY = new Map<string, MobileRig>(
  (Object.keys(MOBILE_CLIP_DURATIONS) as MobileRig[]).map((key) => [key, key])
);
const MOBILE_DURATIONS_BY_KEY = new Map<string, Readonly<Record<string, number>>>(
  (Object.entries(MOBILE_CLIP_DURATIONS) as [MobileRig, Readonly<Record<string, number>>][]).map(
    ([key, value]) => [key, value]
  )
);
const CHAMPION_RIG_BY_ID = new Map<string, MobileRig>();
const CHAMPION_DURATIONS_BY_ID = new Map<string, Readonly<Record<string, number>>>();
for (const [key, value] of MOBILE_DURATIONS_BY_KEY) {
  if (key.endsWith('-base')) {
    const id = key.slice(0, -5);
    CHAMPION_RIG_BY_ID.set(id, key as MobileRig);
    CHAMPION_DURATIONS_BY_ID.set(id, value);
  }
}
const MONSTER_RIG_BY_SPECIES = new Map<string, MobileRig>();
const MONSTER_DURATIONS_BY_SPECIES = new Map<string, Readonly<Record<string, number>>>();
for (const [species, spec] of Object.entries(MONSTERS)) {
  const rig = MOBILE_RIG_BY_KEY.get(spec.rig);
  if (rig) {
    MONSTER_RIG_BY_SPECIES.set(species, rig);
    MONSTER_DURATIONS_BY_SPECIES.set(species, MOBILE_DURATIONS_BY_KEY.get(rig)!);
  }
}
const BLUE_MINION_RIG: Record<string, MobileRig | undefined> = {
  melee: MOBILE_RIG_BY_KEY.get('blue-melee'),
  caster: MOBILE_RIG_BY_KEY.get('blue-caster'),
  siege: MOBILE_RIG_BY_KEY.get('blue-siege'),
  super: MOBILE_RIG_BY_KEY.get('blue-super'),
};
const RED_MINION_RIG: Record<string, MobileRig | undefined> = {
  melee: MOBILE_RIG_BY_KEY.get('red-melee'),
  caster: MOBILE_RIG_BY_KEY.get('red-caster'),
  siege: MOBILE_RIG_BY_KEY.get('red-siege'),
  super: MOBILE_RIG_BY_KEY.get('red-super'),
};
const BLUE_MINION_DURATIONS: Record<string, Readonly<Record<string, number>> | undefined> = {
  melee: MOBILE_DURATIONS_BY_KEY.get('blue-melee'),
  caster: MOBILE_DURATIONS_BY_KEY.get('blue-caster'),
  siege: MOBILE_DURATIONS_BY_KEY.get('blue-siege'),
  super: MOBILE_DURATIONS_BY_KEY.get('blue-super'),
};
const RED_MINION_DURATIONS: Record<string, Readonly<Record<string, number>> | undefined> = {
  melee: MOBILE_DURATIONS_BY_KEY.get('red-melee'),
  caster: MOBILE_DURATIONS_BY_KEY.get('red-caster'),
  siege: MOBILE_DURATIONS_BY_KEY.get('red-siege'),
  super: MOBILE_DURATIONS_BY_KEY.get('red-super'),
};
export function mobileRig(
  unit: Pick<Unit, 'kind' | 'champion' | 'team' | 'monster'>
): MobileRig | null {
  switch (unit.kind) {
    case 'melee':
    case 'caster':
    case 'siege':
    case 'super':
      return (unit.team === 'blue' ? BLUE_MINION_RIG[unit.kind] : unit.team === 'red' ? RED_MINION_RIG[unit.kind] : undefined) ?? null;
    case 'champion':
      return (unit.champion ? CHAMPION_RIG_BY_ID.get(unit.champion) : undefined) ?? null;
    case 'monster':
      return MONSTER_RIG_BY_SPECIES.get(unit.monster!.species) ?? null;
    default:
      return null;
  }
}
export function mobileClipDurations(
  unit: Pick<Unit, 'kind' | 'champion' | 'team' | 'monster'>
): Readonly<Record<string, number>> | undefined {
  switch (unit.kind) {
    case 'melee':
    case 'caster':
    case 'siege':
    case 'super':
      return unit.team === 'blue'
        ? BLUE_MINION_DURATIONS[unit.kind]
        : unit.team === 'red'
          ? RED_MINION_DURATIONS[unit.kind]
          : undefined;
    case 'champion':
      return unit.champion ? CHAMPION_DURATIONS_BY_ID.get(unit.champion) : undefined;
    case 'monster':
      return MONSTER_DURATIONS_BY_SPECIES.get(unit.monster!.species);
    default:
      return undefined;
  }
}
