import {
  AHRI_R_VISUAL_POSE_TICKS,
  AHRI_R_LAYOUT_SOURCE_POSE_TICKS,
} from '../content/ahri-r-visual-timing';
import { validateRVisuals } from './ahri-r-visual-validation';
import { validateEVisuals } from './ahri-e-visual-validation';
import {
  isOriginalChampion,
  ORIGINAL_EFFECT_TICKS,
  ORIGINAL_LINEUP,
  ORIGINAL_PASSIVE_EXPIRY,
  ORIGINAL_SLOTS,
} from '../content/original-lineup';
import { PLAYABLE_CHAMPIONS } from '../content/champion-profiles';
import { ORIGINAL_SLOW_MULTIPLIER } from './original-champions';
import { validCharmDuration } from './ahri-e-visual-history-validation';
import { AHRI_R } from '../content/ahri-r';
import { validateWVisuals } from './ahri-w-visual-validation';
import { validateQProjectileVisuals } from './ahri-q-projectile-visual-validation';
import { validateAhriQCastVisuals } from './ahri-q-cast-visual-validation';
import { validateAhriRecallAudio } from './ahri-recall-audio-validation';
import { validateAhriLifecycleAudio } from './ahri-lifecycle-audio-validation';
import { validateAhriAttackAudio } from './ahri-attack-audio-validation';
import { validatePassiveAudio } from './ahri-passive-audio-validation';
import { validateSpiritRushAudio } from './ahri-spirit-rush-audio-validation';
import { validateFoxFireAudio } from './ahri-fox-fire-audio-validation';
import { validateOrbAudio } from './ahri-orb-audio-validation';
import { BARON_BASIC_CAST_TICKS } from '../content/baron-basic-audio-timing';
import { BARON, RIFT_BARON, baronReadyTick } from '../content/baron';
import { PRIMARY_HIT_HISTORY_TICKS } from '../content/masteryi-primary-hit-timing';
import { validatePassiveTrails } from './masteryi-passive-trails';
import { PASSIVE_TRAIL_HISTORY_TICKS } from '../content/masteryi-passive-trail-timing';
import { validatePrimaryTrailRoots } from './masteryi-primary-trails';
import { PRIMARY_TRAIL_HISTORY_TICKS } from '../content/masteryi-primary-trail-timing';
import { validateSwordGlows } from './masteryi-sword-glow';
import { SWORD_GLOW_TAIL_TICKS } from '../content/masteryi-sword-timing';
import { validateMeditateDamage } from './masteryi-meditate-damage';
import { MEDITATE_DAMAGE_HISTORY_TICKS } from '../content/masteryi-w-damage-timing';
import { validateHighlanderKills } from './masteryi-highlander-kill';
import { HIGHLANDER_KILL_HISTORY_TICKS } from '../content/masteryi-r-kill-timing';
import { validateHighlanderCasts } from './masteryi-highlander-cast';
import { HIGHLANDER_CAST_HISTORY_TICKS } from '../content/masteryi-r-cast-timing';
import { validateAlphaEnds } from './masteryi-q-end';
import { ALPHA_END_HISTORY_TICKS } from '../content/masteryi-q-end-timing';
import { validateAlphaCasts } from './masteryi-q-cast';
import { ALPHA_CAST_HISTORY_TICKS } from '../content/masteryi-q-cast-timing';
import { validateWujuStyleAudio } from './masteryi-wuju-style-audio';
import { validateMeditateAudio } from './masteryi-meditate-audio';
import { validateMeditateBuffs } from './masteryi-meditate-buff';
import { MEDITATE_BUFF_MAX_HISTORY_TICKS } from '../content/masteryi-w-buff-timing';
import { validateMeditateCasts } from './masteryi-meditate-cast';
import { MEDITATE_CAST_HISTORY_TICKS } from '../content/masteryi-w-cast-timing';
import { validateHighlanderAudio } from './masteryi-highlander-audio';
import { validateAlphaContacts } from './masteryi-q-contact-visuals';
import { validateAlphaAudio } from './masteryi-q-audio';
import { ALPHA_CONTACT_HISTORY_TICKS } from '../content/masteryi-q-contact-timing';
import { validateMasterYiAttacks } from './masteryi-aa-presentation';
import { validateLeonaDeaths } from './leona-death-visuals';
import { validateDoubleStrikes } from './masteryi-double-strike';
import { validateWujuStyles } from './masteryi-wuju-style';
import { validateMeditates } from './masteryi-meditate';
import { validateHighlanders } from './masteryi-highlander';
import { validateAlphaStrikes } from './masteryi-alpha-strike';
import { isMeleeChampion } from '../content/champion-profiles';
import { AHRI_Q } from '../content/ahri-q';
import { AHRI_Q_POLICY } from '../content/ahri-q-policy';
import { AHRI_Q_OUTWARD_SECONDS, acceleratingMotion } from './ahri-orb-motion';
import { validateEssences } from './ahri-essence-validation';
import { validateSpiritRushes } from './ahri-spirit-rush-validation';
import { AHRI_E } from '../content/ahri-e';
import { AHRI_E_POLICY } from '../content/ahri-e-policy';
import { AHRI_W } from '../content/ahri-w';
import { AHRI_W_POLICY } from '../content/ahri-w-policy';
import { validateFoxFireCasts } from './ahri-fox-fire-validation';
import { validateDaybreakVisuals } from './leona-q-visuals';
import { validateLeonaAttacks } from './leona-aa-visuals';
import { LEONA_AA_CAST_TICKS, LEONA_AA_HIT_TICKS } from '../content/leona-aa-audio-timing';
import { validateEclipseVisuals } from './leona-w-visuals';
import { validateZenithVisuals } from './leona-e-visual-validation';
import { validateSolarVisuals } from './leona-r-visual-validation';
import solarTiming from '../content/leona-r-history-bounds.json';
import zenithTiming from '../content/leona-e-history-bounds.json';
import eclipseTiming from '../content/leona-w-presentation.json';
import {
  LEONA_Q_CAST_TAIL_TICKS,
  LEONA_Q_HIT_HISTORY_TICKS,
} from '../content/leona-q-presentation';
import { SUNLIGHT_VISUAL_HISTORY_TICKS } from '../content/leona-sunlight-presentation';
import { GAREN_AA_HIT_HISTORY_TICKS } from '../content/garen-aa-particle-timing';
import { validAnimationTimeline, type AnimationTimeline } from './animation-timeline';
import armorMaterials from '../content/attack-sound-materials.json';
import { validateGarenAttacks } from './garen-aa-presentation';
import { GAREN_PASSIVE_HISTORY_TICKS } from '../content/garen-passive-presentation';
import { validatePerseveranceVisual } from './garen-passive-visuals';
import { validateLuxEHits } from './lux-e-hits-validation';
import { LUX_E_HIT_HISTORY_TICKS } from '../content/lux-e-hit';
import { validateLuxEAudio } from './lux-e-audio-validation';
import { validateCharmAudio } from './ahri-charm-audio-validation';
import { BOT_TEAM_POLICY } from '../content/bot-team-policy';
import { MATCH_ROLES, JUNGLE_BOT_POLICY } from '../content/bot-roles';
import { jungleRoute } from './bot-jungle';
import { WARD_SOURCE, WARD_POLICY, wardScaling } from '../content/warding-totem';
import { ORACLE_SOURCE, ORACLE_POLICY, trinketScaling } from '../content/trinkets';
import {
  oracleChildTick,
  oraclePresentationEndTick,
  ORACLE_PRESENTATION_TAIL_TICKS,
  ORACLE_PRESENTATION,
} from '../content/oracle-presentation';
import { distance, type Vec2 } from './math';
import { SCUTTLER_POLICY, RIVER_SIDES } from '../content/scuttler-policy';
import { SUMMONER_SMITE } from '../content/summoner-smite';
import { companionItemKind, isDoranStarter } from '../content/companion-items-policy';
import { isSummonerSlot } from '../content/summoners';
import {
  COMPANION_SOURCE,
  COMPANION_POLICY,
  companionStage,
  COMPANION_PASSIVES,
  COMPANION_PASSIVE_POLICY,
  mosstomperShield,
} from '../content/companion-policy';
import { riverContains, riverHome } from './scuttler';
import { LUX_BINDING_STOP_HISTORY_TICKS } from '../content/lux-binding-presentation';
import { MONSTERS, monsterSpawnClipTicks } from '../content/monsters';
import {
  RIFT_CAMPS,
  campLeadupTicks,
  campMemberHome,
  splitMemberHomes,
  type RiftCampId,
} from '../content/rift-camps';
import type { Battlefield } from './battlefield';
import {
  GROMP_ATTACK_PATH_FRAMES,
  GROMP_ATTACK_VISUAL_TAIL_TICKS,
} from '../content/gromp-attack-presentation';
import {
  BARON_ATTACK_FLIGHT_TAIL_TICKS,
  BARON_ATTACK_HIT_HISTORY_TICKS,
  BARON_ATTACK_PATH_FRAMES,
} from '../content/baron-attack-presentation';
import { sameAnimationTimeline, samePose, sameStructurePose, validPoseFrame } from './pose-history';
import { isStructureKind } from './types';
import { LUX_ILLUMINATION_HISTORY_TICKS } from '../content/lux-illumination-presentation';
import { impactTargetRig, type ImpactRig } from '../content/impact-target';
import {
  STRUCTURE_ANIMATION_PROFILES,
  structureAnimationProfile,
  type StructureRig,
} from '../content/structure-animation';
import { structurePose } from '../render/structure-pose';
import {
  mobileClipDurations,
  MOBILE_CLIP_DURATIONS,
  type MobileRig,
} from '../content/mobile-clip-durations';
import { LUX_IMPACT_HISTORY_TICKS } from '../content/lux-impact-presentation';
import { luxEmissionCount, luxEmissionBirthTick } from '../content/lux-emission';
import { LUX_BASIC_TRAIL } from '../content/lux-basic-trail';
import {
  LUX_ATTACK_PATH_FRAMES,
  LUX_ATTACK_VISUAL_TAIL_TICKS,
} from '../content/lux-attack-presentation';
import { z } from './fast-schema';
import { ITEMS, RECALL_DURATION_TICKS, TICK_RATE } from '../content/rules';
import { ASHE_CASTS } from '../content/ashe-casting';
import { LUX_ILLUMINATION } from '../content/lux-illumination';
import { LUX_E_SOURCE as LUX_E } from '../content/lux-e';
import { LUX_E_POLICY } from '../content/lux-e-policy';
import { LUX_W } from '../content/lux-w';
import { LUX_R } from '../content/lux-r';
import { LUX_BINDING } from '../content/lux-binding';
import { ASHE_E } from '../content/ashe-e';
import { GAREN_W } from '../content/garen-w';
import { GAREN_W_AUDIO_TAIL_TICKS } from '../content/garen-w-audio-timing';
import { GAREN_W_DEFLECT_TAIL_TICKS } from '../content/garen-w-particle-timing';
import { GAREN_E } from '../content/garen-e';
import {
  GAREN_E_DURATION_TICKS,
  GAREN_E_PRESENTATION_TAIL_TICKS,
  garenEStrikes,
  garenEStrikeTick,
} from './garen-e';
import { GAREN_Q } from '../content/garen-q';
import { garenQLandingTick } from '../content/garen-q-presentation';
import { GAREN_Q_AUDIO_TAIL_TICKS } from '../content/garen-q-audio-timing';
import { GAREN_R_REVEAL_TICKS, GAREN_R_WINDUP_TICKS } from '../content/garen-r-policy';
import { GAREN_R_PRESENTATION_TAIL_TICKS } from './garen-r';
import { GAREN_PASSIVE } from '../content/garen-passive';
import { garenQAttackTimingAtLevel } from './garen-attack-timing';
import { LEONA_COMBAT_POLICY } from '../content/leona-combat-policy';
import { LEONA_SPELLS, LEONA_SUNLIGHT } from '../content/leona-spells';
import { HAWKSHOT_PRESENTATION_TAIL_SECONDS } from '../content/hawkshot-linger-timing';
import { ABSOLUTE_MAX_LEVEL, MAX_LEVEL, statPrecision } from './progression';
import {
  CARRY_QUEST_INVENTORY_SLOTS,
  MID_EMPOWERED_RECALL_TICKS,
  maxChampionLevelForQuest,
  maxInventorySlotsForQuest,
} from '../content/role-quests';
import { DRAGON_ELEMENTS, EPIC_OBJECTIVE_TIMING } from '../content/epic-objectives';
import { EXTRA_SLOW_POLICY, isExtraSlowKind } from './extra-slow-policy';
import {
  DEFENSE_SHARD_IDS,
  FLEX_SHARD_IDS,
  KEYSTONE_IDS,
  OFFENSE_SHARD_IDS,
  SECONDARY_RUNE_IDS,
} from '../content/runes';
import { LOST_CHAPTER } from '../content/mage-items';
import { hastedCooldownTicks } from './ability-haste';
import { CREST_OF_CINDERS } from '../content/crest-of-cinders';
import { BLUE_BUFF_DURATION_TICKS, BLUE_BUFF_REGEN_TICKS } from './blue-buff';
import {
  RED_BUFF_DURATION_TICKS,
  RED_BUFF_REGEN_TICKS,
  RED_HEAL_LOCKOUT_TICKS,
  CINDER_BURN_TICKS,
  CINDER_BURN_INTERVAL,
  cinderDamagePerTick,
} from './red-buff';
import type { ZenithPointFrame, ZenithPoseFrame } from './leona-e-visuals';
import type {
  Command,
  LuxImpactFrame,
  Order,
  PlayerState,
  Projectile,
  Unit,
  Team,
} from './types';

declare const __SIMULATION_HASH__: string;
export const SNAPSHOT_RULESET = __SIMULATION_HASH__;
export const SNAPSHOT_VERSION = 193;
const WITNESSED_CAMP_TIMERS_RULESET =
  '4eb97df72af49f24bab70c831c683b74499a331155093d44fce6e37a4bd459e1';
const MILESTONE7_RULESETS = [
  '3627a2c16eda1293133601d28228f0cf913af54fd1f2a72aee0349e78ea39e56',
  '2daecf45cc420c7b062fc63c343c530a60450c1501f79fd57fd40256ee333c77',
];
const MILESTONE8_RULESETS = [
  '3e7c02a0e1111c87e1000524899247258d8f916efb0b00944a4eb4754c23df2a',
  'bf0a46cff65fb8997c4f7ad5846dffd9c308118612f39111125d1929a30ca869',
];
const MILESTONE9_RULESETS = [
  '878d8aaf2b241c5b515b21c68ee3efb33e35ceeae4b5e442240e2deb1c6e76a2',
];
const MILESTONE10_RULESETS = [
  'c1e9395085d05e5450340fac5433787d3bac9b05b8d675e6b43efa8a8b334341',
];
const MILESTONE11_RULESET = '578c93f0c76c1740a83fb7617b08563944ecf406bc06902ccdc6739c9347f326';
const FLASH_FACING_RULESET = '985aa6c8936fd1f0e4aeb858c755e87342fb2399d3abda4bc44e72df61f4e7f8';
const MILESTONE6_RULESET = 'e5e3cc7f70fae406cd8bf03ba5a5a90fc7dc87ab2e931ad190b5fe099897cad0';
const nonnegative = z.number().nonnegative();
const tick = z.number().int().nonnegative().max(Number.MAX_SAFE_INTEGER);
const score = nonnegative.max(Number.MAX_SAFE_INTEGER).refine((v) => statPrecision(v) === v);
const maxCampMembers = Math.max(...RIFT_CAMPS.map((c) => c.members.length));
const id = z.number().int().positive().max(Number.MAX_SAFE_INTEGER);
const ITEM_ID_SET = new Set<string>(ITEMS.map((item) => item.id));

const isObj = (v: unknown): v is Record<string, unknown> =>
  v !== null && typeof v === 'object' && !Array.isArray(v);
const exactKeys = (o: Record<string, unknown>, n: number): boolean => {
  let c = 0;
  for (const _ in o) if (++c > n) return false;
  return c === n;
};
const isFiniteNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const isNonNegNum = (v: unknown): v is number =>
  typeof v === 'number' && Number.isFinite(v) && v >= 0;
const isTickVal = (v: unknown): v is number =>
  typeof v === 'number' && Number.isInteger(v) && v >= 0 && v <= Number.MAX_SAFE_INTEGER;
const isIdVal = (v: unknown): v is number =>
  typeof v === 'number' && Number.isInteger(v) && v >= 1 && v <= Number.MAX_SAFE_INTEGER;
const isTeamVal = (v: unknown): v is Team => v === 'blue' || v === 'red';
const isPoint = (v: unknown): v is Vec2 =>
  isObj(v) && exactKeys(v, 2) && isFiniteNum(v.x) && isFiniteNum(v.y);
const isUniqueAudience = (v: unknown): v is Team[] =>
  Array.isArray(v) &&
  (v.length === 0 ||
    (v.length === 1 && isTeamVal(v[0])) ||
    (v.length === 2 && ((v[0] === 'blue' && v[1] === 'red') || (v[0] === 'red' && v[1] === 'blue'))));
const isAudienceMax2 = (v: unknown): v is Team[] =>
  Array.isArray(v) &&
  (v.length === 0 ||
    (v.length === 1 && isTeamVal(v[0])) ||
    (v.length === 2 && isTeamVal(v[0]) && isTeamVal(v[1])));
const isOrderedAudience = (v: unknown): v is Team[] =>
  Array.isArray(v) &&
  (v.length === 0 ||
    (v.length === 1 && isTeamVal(v[0])) ||
    (v.length === 2 && v[0] === 'blue' && v[1] === 'red'));
const isPoseLayer = (v: unknown): boolean =>
  isObj(v) &&
  exactKeys(v, 6) &&
  typeof v.clip === 'string' &&
  v.clip.length <= 100 &&
  isNonNegNum(v.time) &&
  isNonNegNum(v.rate) &&
  typeof v.loop === 'boolean' &&
  isNonNegNum(v.unclampedTime) &&
  isFiniteNum(v.weight) &&
  v.weight >= 0 &&
  v.weight <= 1;
const isAnimationTimeline = (v: unknown): v is AnimationTimeline => {
  if (!isObj(v) || !exactKeys(v, 3) || !isTickVal(v.tick)) return false;
  const p = v.primary;
  if (
    !isObj(p) ||
    !exactKeys(p, 8) ||
    (p.kind !== 'spawn' &&
      p.kind !== 'cast' &&
      p.kind !== 'recall' &&
      p.kind !== 'attack' &&
      p.kind !== 'run' &&
      p.kind !== 'idle' &&
      p.kind !== 'death') ||
    typeof p.clip !== 'string' ||
    p.clip.length > 100 ||
    !isNonNegNum(p.time) ||
    !isNonNegNum(p.rate) ||
    typeof p.loop !== 'boolean' ||
    !isNonNegNum(p.unclampedTime) ||
    typeof p.cut !== 'boolean' ||
    typeof p.settled !== 'boolean'
  )
    return false;
  const tr = v.transition;
  if (tr === null) return true;
  if (!isObj(tr) || !exactKeys(tr, 2) || !isTickVal(tr.startTick) || !Array.isArray(tr.outgoing))
    return false;
  const out = tr.outgoing;
  if (out.length > 64) return false;
  for (let i = 0; i < out.length; i++) if (!isPoseLayer(out[i])) return false;
  return true;
};
const isStructurePose = (v: unknown): boolean =>
  isObj(v) &&
  exactKeys(v, 4) &&
  (v.kind === 'idle' || v.kind === 'destroyed' || v.kind === 'dead-idle') &&
  typeof v.clip === 'string' &&
  v.clip.length <= 100 &&
  isNonNegNum(v.time) &&
  typeof v.loop === 'boolean';
const isSavedPoseFrame = (v: unknown): v is LuxImpactFrame =>
  isObj(v) &&
  exactKeys(v, 6) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  (v.structurePose === null || isStructurePose(v.structurePose)) &&
  (v.animationTimeline === null || isAnimationTimeline(v.animationTimeline));
const isDaybreakFrame = (v: unknown): v is ZenithPoseFrame =>
  isObj(v) &&
  exactKeys(v, 7) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  (v.structurePose === null || isStructurePose(v.structurePose)) &&
  (v.animationTimeline === null || isAnimationTimeline(v.animationTimeline)) &&
  isUniqueAudience(v.audience);
const isSolarPoseFrame = (v: unknown): v is ZenithPoseFrame & { areaAudience: Team[] } =>
  isObj(v) &&
  exactKeys(v, 8) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  (v.structurePose === null || isStructurePose(v.structurePose)) &&
  (v.animationTimeline === null || isAnimationTimeline(v.animationTimeline)) &&
  isUniqueAudience(v.audience) &&
  isUniqueAudience(v.areaAudience);
const isBaronPoseFrame = (v: unknown): v is ZenithPoseFrame =>
  isObj(v) &&
  exactKeys(v, 7) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  (v.structurePose === null || isStructurePose(v.structurePose)) &&
  (v.animationTimeline === null || isAnimationTimeline(v.animationTimeline)) &&
  isOrderedAudience(v.audience);
const isZenithRootFrame = (v: unknown): v is ZenithPointFrame =>
  isObj(v) &&
  exactKeys(v, 5) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  isUniqueAudience(v.audience);
const isZenithFlightFrame = (
  v: unknown
): v is { tick: number; x: number; y: number; remaining: number; audience: Team[] } =>
  isObj(v) &&
  exactKeys(v, 5) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.remaining) &&
  v.remaining >= 0 &&
  v.remaining <= LEONA_SPELLS.e.missile.castRange &&
  isUniqueAudience(v.audience);
const isAhriQProjFrame = (
  v: unknown
): v is {
  tick: number;
  x: number;
  y: number;
  facing: number;
  sourcePoint: Vec2;
  audience: Team[];
} =>
  isObj(v) &&
  exactKeys(v, 6) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  isPoint(v.sourcePoint) &&
  isAudienceMax2(v.audience);
const isLuxAttackFrame = (
  v: unknown
): v is { tick: number; x: number; y: number; facing: number; trailDistance: number } =>
  isObj(v) &&
  exactKeys(v, 5) &&
  isTickVal(v.tick) &&
  isFiniteNum(v.x) &&
  isFiniteNum(v.y) &&
  isFiniteNum(v.facing) &&
  isNonNegNum(v.trailDistance);
const isAnimClock = (v: unknown): v is { startTick: number; previous: number; current: number } =>
  isObj(v) &&
  exactKeys(v, 3) &&
  isTickVal(v.startTick) &&
  isNonNegNum(v.previous) &&
  isNonNegNum(v.current);
const isOrderVal = (v: unknown): v is Order => {
  if (!isObj(v)) return false;
  const type = v.type;
  if (type === 'idle') return exactKeys(v, 1);
  if (type === 'move' || type === 'attackMove') return exactKeys(v, 2) && isPoint(v.point);
  if (type === 'attack') return exactKeys(v, 2) && isIdVal(v.target);
  return false;
};
function strictArray<T>(min: number, max: number, check: (item: unknown) => item is T) {
  return z.custom<T[]>((v) => {
    if (!Array.isArray(v) || v.length < min || v.length > max) return false;
    for (let i = 0; i < v.length; i++) if (!check(v[i])) return false;
    return true;
  });
}

const isPosNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v) && v > 0;
const isMat16 = (v: unknown): v is number[] => {
  if (!Array.isArray(v) || v.length !== 16) return false;
  for (let i = 0; i < 16; i++) if (!isFiniteNum(v[i])) return false;
  return true;
};
const mat16 = z.custom<number[]>(isMat16);
const parseDeadline = (v: unknown): number | undefined => {
  if (v === 'Infinity') return Infinity;
  if (isTickVal(v)) return v;
  return undefined;
};
const UNIT_KIND_SET = new Set<string>([
  'champion',
  'melee',
  'caster',
  'siege',
  'super',
  'turret',
  'inhibitor',
  'nexus',
  'dummy',
  'monster',
  'ward',
]);
const PLAYABLE_CHAMPION_SET = new Set<string>(PLAYABLE_CHAMPIONS);
const MONSTER_SPECIES_SET = new Set<string>([
  'gromp',
  'blue',
  'red',
  'wolf',
  'wolf-mini',
  'raptor',
  'raptor-mini',
  'krug',
  'krug-medium',
  'krug-mini',
  'scuttler',
  'baron',
  'dragon-fire',
  'dragon-earth',
  'dragon-water',
  'dragon-air',
  'dragon-hextech',
  'dragon-chemtech',
  'elder-dragon',
  'riftherald',
  'voidgrub',
]);
const MONSTER_PHASE_SET = new Set<string>(['spawning', 'idle', 'engaged', 'returning']);
const MONSTER_SPAWN_CLIP_SET = new Set<string>([
  'spawn',
  'spawn_mini1',
  'spawn_mini2',
  'north_spawn',
  'spawn2',
  'spawn3',
  'spawn4',
  'north_spawn2',
  'north_spawn3',
  'north_spawn4',
  'spawn_nj',
  'spawn_north_jung',
]);
const SLOW_KIND_SET = new Set<string>([
  'frost',
  'critical-frost',
  'crystal-arrow',
  'lucent',
  'solar-flare',
  'original',
  'cinders',
  'smite',
  'scorchclaw',
  ...Object.keys(EXTRA_SLOW_POLICY).filter(isExtraSlowKind),
]);
const CINDER_DAMAGE_SET = new Set<number>(
  Array.from({ length: ABSOLUTE_MAX_LEVEL }, (_, i) =>
    cinderDamagePerTick(Math.min(MAX_LEVEL, i + 1))
  )
);
const STRUCTURE_ROLE_SET = new Set<string>([
  'outer-turret',
  'inner-turret',
  'inhibitor-turret',
  'nexus-turret',
  'inhibitor',
  'nexus',
]);
const LANE_NAME_SET = new Set<string>(['top', 'mid', 'bot']);
const isRankVal = (v: unknown): v is number =>
  typeof v === 'number' && Number.isInteger(v) && v >= 1 && v <= 5;
const isPendingSpawn = (
  v: unknown
): v is { tick: number; kind: Exclude<Unit['kind'], 'monster'>; team: Team; lane: number; offset: number } =>
  isObj(v) &&
  exactKeys(v, 5) &&
  isTickVal(v.tick) &&
  typeof v.kind === 'string' &&
  v.kind !== 'monster' &&
  UNIT_KIND_SET.has(v.kind) &&
  isTeamVal(v.team) &&
  isTickVal(v.lane) &&
  isTickVal(v.offset);

function isAttackCycleVal(v: unknown): boolean {
  if (!isObj(v)) return false;
  let expected = 3;
  if (!isTickVal(v.startTick) || !isTickVal(v.endTick) || typeof v.empowered !== 'boolean')
    return false;
  if (v.endTick <= v.startTick) return false;
  if (v.critical !== undefined) {
    if (v.critical !== true) return false;
    expected++;
  }
  if (v.garenQRank !== undefined) {
    if (!isRankVal(v.garenQRank)) return false;
    expected++;
  }
  if (v.garenQReleaseTick !== undefined) {
    if (!isTickVal(v.garenQReleaseTick)) return false;
    expected++;
  }
  if (v.leonaEclipse !== undefined) {
    if (v.leonaEclipse !== true) return false;
    expected++;
  }
  if (v.leonaQRank !== undefined) {
    if (!isRankVal(v.leonaQRank)) return false;
    expected++;
  }
  if (v.leonaQStartTick !== undefined) {
    if (!isTickVal(v.leonaQStartTick)) return false;
    expected++;
  }
  if (v.leonaQReleaseTick !== undefined) {
    if (!isTickVal(v.leonaQReleaseTick)) return false;
    expected++;
  }
  if (!exactKeys(v, expected)) return false;
  const leonaCount =
    (v.leonaQRank !== undefined ? 1 : 0) +
    (v.leonaQStartTick !== undefined ? 1 : 0) +
    (v.leonaQReleaseTick !== undefined ? 1 : 0);
  if (leonaCount !== (v.leonaQRank === undefined ? 0 : 3)) return false;
  if ((v.garenQRank !== undefined) !== (v.garenQReleaseTick !== undefined)) return false;
  if (
    v.garenQReleaseTick !== undefined &&
    !(
      (v.garenQReleaseTick as number) > (v.startTick as number) &&
      (v.garenQReleaseTick as number) < (v.endTick as number)
    )
  )
    return false;
  return true;
}

function isUnitVal(v: unknown): v is Unit {
  if (!isObj(v)) return false;
  // Required fields (56 total)
  if (!isIdVal(v.id)) return false;
  if (typeof v.kind !== 'string' || !UNIT_KIND_SET.has(v.kind)) return false;
  if (v.team !== 'blue' && v.team !== 'red' && v.team !== 'neutral') return false;
  if (typeof v.name !== 'string' || v.name.length > 200) return false;
  if (!isFiniteNum(v.x) || !isFiniteNum(v.y) || !isPoint(v.previous) || !isFiniteNum(v.facing))
    return false;
  if (v.animationTimeline !== null && !isAnimationTimeline(v.animationTimeline)) return false;
  if (v.idleClock !== null && !isAnimClock(v.idleClock)) return false;
  if (v.runClock !== null && !isAnimClock(v.runClock)) return false;
  if (
    !isNonNegNum(v.radius) ||
    !isNonNegNum(v.hp) ||
    !isPosNum(v.maxHp) ||
    !isNonNegNum(v.mana) ||
    !isNonNegNum(v.maxMana) ||
    !isNonNegNum(v.damage) ||
    !isFiniteNum(v.armor) ||
    !isFiniteNum(v.magicResist) ||
    !isNonNegNum(v.range) ||
    !isNonNegNum(v.speed) ||
    !isTickVal(v.attackPeriod) ||
    !isTickVal(v.windupTicks) ||
    !isNonNegNum(v.missileSpeed)
  )
    return false;
  if (!isOrderVal(v.order)) return false;
  if (!Array.isArray(v.path) || v.path.length > 10000) return false;
  for (let i = 0; i < v.path.length; i++) if (!isPoint(v.path[i])) return false;
  if (v.pathTarget !== null && !isPoint(v.pathTarget)) return false;
  if (v.pathDestination !== null && !isPoint(v.pathDestination)) return false;
  const nextPathTick = parseDeadline(v.nextPathTick);
  if (nextPathTick === undefined) return false;
  if (v.lane !== null && !isTickVal(v.lane)) return false;
  if (!isTickVal(v.laneWaypoint)) return false;
  if (v.attackTarget !== null && !isIdVal(v.attackTarget)) return false;
  if (v.attackCycle !== null && !isAttackCycleVal(v.attackCycle)) return false;
  let releaseTick: number | null = null;
  if (v.releaseTick !== null) {
    const d = parseDeadline(v.releaseTick);
    if (d === undefined) return false;
    releaseTick = d;
  }
  const nextAttackTick = parseDeadline(v.nextAttackTick);
  const slowUntil = parseDeadline(v.slowUntil);
  if (nextAttackTick === undefined || slowUntil === undefined) return false;
  if (!isFiniteNum(v.slowMultiplier) || v.slowMultiplier < 0 || v.slowMultiplier > 1) return false;
  if (!Array.isArray(v.slows) || v.slows.length > 10000) return false;
  for (let i = 0; i < v.slows.length; i++) {
    const s = v.slows[i];
    if (
      !isObj(s) ||
      !exactKeys(s, 6) ||
      !isIdVal(s.sourceId) ||
      typeof s.kind !== 'string' ||
      !SLOW_KIND_SET.has(s.kind) ||
      !isTickVal(s.startTick) ||
      !isTickVal(s.endTick) ||
      !isFiniteNum(s.startMultiplier) ||
      s.startMultiplier < 0 ||
      s.startMultiplier >= 1 ||
      !isFiniteNum(s.endMultiplier) ||
      s.endMultiplier < 0 ||
      s.endMultiplier > 1 ||
      s.endTick <= s.startTick ||
      s.endMultiplier < s.startMultiplier
    )
      return false;
  }
  if (v.criticalSlow !== null) {
    const cs = v.criticalSlow;
    if (
      !isObj(cs) ||
      !exactKeys(cs, 4) ||
      typeof cs.startTick !== 'number' ||
      !Number.isInteger(cs.startTick) ||
      cs.startTick < 0 ||
      typeof cs.endTick !== 'number' ||
      !Number.isInteger(cs.endTick) ||
      cs.endTick < 0 ||
      !isFiniteNum(cs.startMultiplier) ||
      cs.startMultiplier < 0 ||
      cs.startMultiplier > 1 ||
      !isFiniteNum(cs.endMultiplier) ||
      cs.endMultiplier < 0 ||
      cs.endMultiplier > 1 ||
      cs.endTick <= cs.startTick ||
      cs.startMultiplier > cs.endMultiplier
    )
      return false;
  }
  if (v.charm !== null) {
    const ch = v.charm;
    if (
      !isObj(ch) ||
      !exactKeys(ch, 5) ||
      !isIdVal(ch.sourceId) ||
      !isRankVal(ch.rank) ||
      !isTickVal(ch.startTick) ||
      !isTickVal(ch.endTick) ||
      typeof ch.tenacityApplied !== 'boolean'
    )
      return false;
  }
  const stunUntil = parseDeadline(v.stunUntil);
  const rootUntil = parseDeadline(v.rootUntil);
  const silenceUntil = parseDeadline(v.silenceUntil);
  if (stunUntil === undefined || rootUntil === undefined || silenceUntil === undefined)
    return false;
  if (!Array.isArray(v.shields) || v.shields.length > 10000) return false;
  for (let i = 0; i < v.shields.length; i++) {
    const sh = v.shields[i];
    if (!isObj(sh) || !isIdVal(sh.sourceId) || !isPosNum(sh.amount) || !isTickVal(sh.endTick))
      return false;
    let shKeys = 3;
    if (sh.prismaticCastTick !== undefined) {
      if (!isTickVal(sh.prismaticCastTick)) return false;
      shKeys++;
    }
    if (sh.companionGrantTick !== undefined) {
      if (!isTickVal(sh.companionGrantTick)) return false;
      shKeys++;
    }
    if (sh.blackShield !== undefined) {
      if (sh.blackShield !== true) return false;
      shKeys++;
    }
    if (sh.mountainSoul !== undefined) {
      if (sh.mountainSoul !== true) return false;
      shKeys++;
    }
    if (!exactKeys(sh, shKeys)) return false;
  }
  if (!Array.isArray(v.illumination) || v.illumination.length > 10000) return false;
  for (let i = 0; i < v.illumination.length; i++) {
    const il = v.illumination[i];
    if (!isObj(il) || !exactKeys(il, 2) || !isIdVal(il.sourceId) || !isTickVal(il.endTick))
      return false;
  }
  if (v.sunlight !== null) {
    const sl = v.sunlight;
    if (
      !isObj(sl) ||
      !exactKeys(sl, 3) ||
      !isIdVal(sl.sourceId) ||
      !isTickVal(sl.startTick) ||
      !isTickVal(sl.endTick)
    )
      return false;
  }
  if (!Array.isArray(v.scorchclawBurns) || v.scorchclawBurns.length > 10) return false;
  for (let i = 0; i < v.scorchclawBurns.length; i++) {
    const sb = v.scorchclawBurns[i];
    if (
      !isObj(sb) ||
      !exactKeys(sb, 6) ||
      !isIdVal(sb.sourceId) ||
      !isTickVal(sb.startTick) ||
      !isTickVal(sb.endTick) ||
      !isTickVal(sb.nextTick) ||
      !isPosNum(sb.capturedMaxHp) ||
      !isPosNum(sb.damagePerTick)
    )
      return false;
  }
  if (v.cinderBurn !== null) {
    const cb = v.cinderBurn;
    if (
      !isObj(cb) ||
      !exactKeys(cb, 6) ||
      !isIdVal(cb.sourceId) ||
      !isTickVal(cb.phaseTick) ||
      !isTickVal(cb.appliedTick) ||
      !isTickVal(cb.endTick) ||
      !isTickVal(cb.nextTick) ||
      typeof cb.damagePerTick !== 'number' ||
      !CINDER_DAMAGE_SET.has(cb.damagePerTick)
    )
      return false;
  }
  if (!Array.isArray(v.garenEShreds) || v.garenEShreds.length > 10000) return false;
  for (let i = 0; i < v.garenEShreds.length; i++) {
    const gs = v.garenEShreds[i];
    if (
      !isObj(gs) ||
      !exactKeys(gs, 3) ||
      !isIdVal(gs.sourceId) ||
      !isTickVal(gs.startTick) ||
      !isTickVal(gs.endTick)
    )
      return false;
  }
  if (!isTickVal(v.summonerHealReductionUntil)) return false;
  const summonerHealSpeedUntil = parseDeadline(v.summonerHealSpeedUntil);
  if (summonerHealSpeedUntil === undefined) return false;
  if (v.deadAt !== null && !isTickVal(v.deadAt)) return false;
  if (typeof v.ai !== 'boolean' || typeof v.aiRetreating !== 'boolean') return false;
  const nextThink = parseDeadline(v.nextThink);
  if (nextThink === undefined) return false;
  let respawnTick: number | null = null;
  if (v.respawnTick !== null) {
    const d = parseDeadline(v.respawnTick);
    if (d === undefined) return false;
    respawnTick = d;
  }

  // Optional fields (23 possible)
  let expected = 56;
  let wardExpire: number | undefined;
  let wardReveal: number | undefined;
  if (v.ward !== undefined) {
    const w = v.ward;
    if (!isObj(w) || !isIdVal(w.ownerId) || !isTickVal(w.createdTick)) return false;
    wardExpire = parseDeadline(w.expireTick);
    wardReveal = parseDeadline(w.revealUntil);
    if (wardExpire === undefined || wardReveal === undefined) return false;
    let wKeys = 4;
    if (w.variant !== undefined) {
      if (w.variant !== 'farsight' && w.variant !== 'control') return false;
      wKeys++;
    }
    if (w.faelightId !== undefined) {
      if (typeof w.faelightId !== 'string' || w.faelightId.length > 64) return false;
      wKeys++;
    }
    if (!exactKeys(w, wKeys)) return false;
    expected++;
  }
  if (v.champion !== undefined) {
    if (typeof v.champion !== 'string' || !PLAYABLE_CHAMPION_SET.has(v.champion)) return false;
    expected++;
  }
  if (v.monster !== undefined) {
    const m = v.monster;
    if (
      !isObj(m) ||
      typeof m.species !== 'string' ||
      !MONSTER_SPECIES_SET.has(m.species) ||
      !isPoint(m.home) ||
      typeof m.phase !== 'string' ||
      !MONSTER_PHASE_SET.has(m.phase) ||
      (m.targetId !== null && !isIdVal(m.targetId))
    )
      return false;
    let mKeys = 5;
    if (m.spawn !== null) {
      const sp = m.spawn;
      if (
        !isObj(sp) ||
        !exactKeys(sp, 3) ||
        !isTickVal(sp.startTick) ||
        !isTickVal(sp.readyTick) ||
        typeof sp.clip !== 'string' ||
        !MONSTER_SPAWN_CLIP_SET.has(sp.clip)
      )
        return false;
    }
    if (m.scuttle !== undefined) {
      const sc = m.scuttle;
      if (
        !isObj(sc) ||
        !exactKeys(sc, 7) ||
        (sc.river !== 'dragon' && sc.river !== 'baron') ||
        typeof sc.destination !== 'number' ||
        !Number.isInteger(sc.destination) ||
        sc.destination < 0 ||
        sc.destination > 4 ||
        (sc.direction !== -1 && sc.direction !== 1) ||
        !isTickVal(sc.nextThinkTick) ||
        (sc.grazeUntil !== null && !isTickVal(sc.grazeUntil)) ||
        (sc.fleeUntil !== null && !isTickVal(sc.fleeUntil)) ||
        (sc.lastDamageTick !== null && !isTickVal(sc.lastDamageTick))
      )
        return false;
      mKeys++;
    }
    if (!exactKeys(m, mKeys)) return false;
    expected++;
  }
  if (v.goldBounty !== undefined) {
    if (!isNonNegNum(v.goldBounty)) return false;
    expected++;
  }
  if (v.experienceBounty !== undefined) {
    if (!isNonNegNum(v.experienceBounty)) return false;
    expected++;
  }
  if (v.corpseLifetimeTicks !== undefined) {
    if (!isTickVal(v.corpseLifetimeTicks)) return false;
    expected++;
  }
  if (v.hemorrhage !== undefined) {
    const h = v.hemorrhage;
    if (
      !isObj(h) ||
      !exactKeys(h, 4) ||
      !isIdVal(h.sourceId) ||
      !isRankVal(h.stacks) ||
      !isTickVal(h.endTick) ||
      !isTickVal(h.nextTick)
    )
      return false;
    expected++;
  }
  if (v.essenceFlux !== undefined) {
    const ef = v.essenceFlux;
    if (
      !isObj(ef) ||
      !exactKeys(ef, 3) ||
      !isIdVal(ef.sourceId) ||
      !isRankVal(ef.rank) ||
      !isTickVal(ef.endTick)
    )
      return false;
    expected++;
  }
  if (v.cleaverStacks !== undefined) {
    if (
      typeof v.cleaverStacks !== 'number' ||
      !Number.isInteger(v.cleaverStacks) ||
      v.cleaverStacks < 0 ||
      v.cleaverStacks > 5
    )
      return false;
    expected++;
  }
  if (v.cleaverUntilTick !== undefined) {
    if (!isTickVal(v.cleaverUntilTick)) return false;
    expected++;
  }
  if (v.liandryBurn !== undefined) {
    const lb = v.liandryBurn;
    if (
      !isObj(lb) ||
      !exactKeys(lb, 3) ||
      !isIdVal(lb.sourceId) ||
      !isTickVal(lb.endTick) ||
      !isTickVal(lb.nextTick)
    )
      return false;
    expected++;
  }
  if (v.grievousWoundsUntil !== undefined) {
    if (!isTickVal(v.grievousWoundsUntil)) return false;
    expected++;
  }
  if (v.viArmorShredUntil !== undefined) {
    if (!isTickVal(v.viArmorShredUntil)) return false;
    expected++;
  }
  if (v.ptaExposedUntil !== undefined) {
    if (!isTickVal(v.ptaExposedUntil)) return false;
    expected++;
  }
  if (v.voidTouchBurn !== undefined) {
    const vb = v.voidTouchBurn;
    if (
      !isObj(vb) ||
      !isIdVal(vb.sourceId) ||
      !isPosNum(vb.dps) ||
      !isTickVal(vb.endTick) ||
      !isTickVal(vb.nextTick)
    )
      return false;
    let vbKeys = 4;
    if (vb.intervalTicks !== undefined) {
      if (vb.intervalTicks !== EPIC_OBJECTIVE_TIMING.voidTouchTickInterval) return false;
      vbKeys++;
    }
    if (!exactKeys(vb, vbKeys)) return false;
    expected++;
  }
  if (v.elderBurn !== undefined) {
    const eb = v.elderBurn;
    if (
      !isObj(eb) ||
      !exactKeys(eb, 4) ||
      !isIdVal(eb.sourceId) ||
      !isPosNum(eb.dps) ||
      !isTickVal(eb.endTick) ||
      !isTickVal(eb.nextTick)
    )
      return false;
    expected++;
  }
  if (v.dariusWRefundPending !== undefined) {
    const dw = v.dariusWRefundPending;
    if (
      !isObj(dw) ||
      !exactKeys(dw, 3) ||
      !isIdVal(dw.casterId) ||
      !isTickVal(dw.tick) ||
      !isRankVal(dw.rank)
    )
      return false;
    expected++;
  }
  if (v.lastCombatTick !== undefined) {
    if (!isTickVal(v.lastCombatTick)) return false;
    expected++;
  }
  if (v.summonedObjective !== undefined) {
    if (v.summonedObjective !== 'voidmite' && v.summonedObjective !== 'rift-herald') return false;
    expected++;
  }
  if (v.structureTransform !== undefined) {
    if (!isMat16(v.structureTransform)) return false;
    expected++;
  }
  if (v.structureKnowledge !== undefined) {
    const sk = v.structureKnowledge;
    if (
      !isObj(sk) ||
      !exactKeys(sk, 2) ||
      (sk.blue !== null && !isTickVal(sk.blue)) ||
      (sk.red !== null && !isTickVal(sk.red))
    )
      return false;
    expected++;
  }
  if (v.structureIdle !== undefined) {
    const si = v.structureIdle;
    if (
      !isObj(si) ||
      !exactKeys(si, 2) ||
      !isTickVal(si.startTick) ||
      !isObj(si.observedStartTicks) ||
      !exactKeys(si.observedStartTicks, 2) ||
      !isTickVal(si.observedStartTicks.blue) ||
      !isTickVal(si.observedStartTicks.red)
    )
      return false;
    expected++;
  }
  if (v.structure !== undefined) {
    const st = v.structure;
    if (
      !isObj(st) ||
      !exactKeys(st, 4) ||
      typeof st.role !== 'string' ||
      !STRUCTURE_ROLE_SET.has(st.role) ||
      (st.lane !== null && (typeof st.lane !== 'string' || !LANE_NAME_SET.has(st.lane))) ||
      !isNonNegNum(st.healthBarHeight) ||
      !isNonNegNum(st.regenPerSecond)
    )
      return false;
    expected++;
  }
  if (!exactKeys(v, expected)) return false;

  // Unit-level refinements
  if ((v.kind === 'champion') !== (v.champion !== undefined)) return false;
  if (v.hp > v.maxHp || v.mana > v.maxMana) return false;
  const ac = v.attackCycle as Unit['attackCycle'];
  if (ac) {
    if (ac.empowered && v.champion !== 'ashe') return false;
    if (ac.garenQRank !== undefined && v.champion !== 'garen') return false;
    if (ac.critical && v.kind !== 'champion') return false;
    if (ac.leonaEclipse && (v.champion !== 'leona' || ac.critical || ac.leonaQRank !== undefined))
      return false;
    if (ac.leonaQRank !== undefined && v.champion !== 'leona') return false;
  }
  if ((v.kind === 'monster') !== (v.team === 'neutral') || (v.kind === 'monster') !== !!v.monster)
    return false;
  const mon = v.monster as Unit['monster'];
  if (mon) {
    if (
      v.ai ||
      v.lane !== null ||
      respawnTick !== null ||
      v.structure ||
      v.structureTransform ||
      v.structureKnowledge ||
      v.structureIdle ||
      (mon.phase === 'engaged') !== (mon.targetId !== null)
    )
      return false;
    const ord = v.order as Order;
    if (v.charm) {
      if (releaseTick !== null || ac !== null || (ord.type !== 'idle' && ord.type !== 'move'))
        return false;
    } else if (mon.species === 'scuttler') {
      if (ord.type !== 'idle' && ord.type !== 'move') return false;
    } else if (mon.phase === 'engaged') {
      if (ord.type !== 'idle' && ord.type !== 'attack') return false;
    } else {
      if (releaseTick !== null || ac !== null) return false;
      if (mon.phase === 'idle' || mon.phase === 'spawning') {
        if (ord.type !== 'idle') return false;
      } else if (
        ord.type !== 'move' ||
        ord.point.x !== mon.home.x ||
        ord.point.y !== mon.home.y
      ) {
        return false;
      }
    }
  }

  // Normalize 'Infinity' deadlines to numeric Infinity in-place on freshly JSON.parse'd objects.
  if (v.nextPathTick === 'Infinity') v.nextPathTick = nextPathTick;
  if (v.releaseTick === 'Infinity') v.releaseTick = releaseTick;
  if (v.nextAttackTick === 'Infinity') v.nextAttackTick = nextAttackTick;
  if (v.slowUntil === 'Infinity') v.slowUntil = slowUntil;
  if (v.stunUntil === 'Infinity') v.stunUntil = stunUntil;
  if (v.rootUntil === 'Infinity') v.rootUntil = rootUntil;
  if (v.silenceUntil === 'Infinity') v.silenceUntil = silenceUntil;
  if (v.summonerHealSpeedUntil === 'Infinity') v.summonerHealSpeedUntil = summonerHealSpeedUntil;
  if (v.nextThink === 'Infinity') v.nextThink = nextThink;
  if (v.respawnTick === 'Infinity') v.respawnTick = respawnTick;
  if (v.ward !== undefined) {
    const w = v.ward as Record<string, unknown>;
    if (w.expireTick === 'Infinity') w.expireTick = wardExpire;
    if (w.revealUntil === 'Infinity') w.revealUntil = wardReveal;
  }
  return true;
}

const uniqueAudience = z.custom<Team[]>(isUniqueAudience);
const audienceMax2 = z.custom<Team[]>(isAudienceMax2);
const animationTimeline = z.custom<AnimationTimeline>(isAnimationTimeline);
const savedPoseFrame = z.custom<LuxImpactFrame>(isSavedPoseFrame);
const deadline: z.ZodType<number> = z.unknown().transform((v, ctx) => {
  if (v === 'Infinity') return Infinity;
  if (isTickVal(v)) return v;
  ctx.addIssue({ code: 'custom', message: 'Invalid deadline' });
  return z.NEVER;
});
// A captured recharge may outlive a sale, quest, drake or rune change. Accept every
// duration produced by integer haste in 0..300 across up to 7 slots.
const reachableHaste = Array.from({ length: 301 }, (_, i) => i);
const rechargeDurations = new Set(
  ASHE_E.rechargeSecondsByRank.flatMap((seconds) =>
    reachableHaste.map((totalHaste) => hastedCooldownTicks(seconds, totalHaste))
  )
);
const team = z.enum(['blue', 'red']);
const faction = z.enum(['blue', 'red', 'neutral']);
const point = z.custom<Vec2>(isPoint);
const eVisualPose = z.strictObject({
  tick,
  point,
  facing: z.number(),
  radius: z.number().positive(),
  audience: audienceMax2,
  animationTimeline: animationTimeline.nullable(),
});
const rVisualAnchor = z.strictObject({ tick, point, audience: audienceMax2 });
const rVisualFrame = z.strictObject({ ...rVisualAnchor.shape, previous: point });
const rVisualActorEnd = z.strictObject({
  tick,
  reason: z.enum(['death', 'removed']),
  pose: eVisualPose,
});
const rVisualReset = z.strictObject({
  essenceId: id,
  victimId: id,
  spawnTick: tick,
  consumeTick: tick,
  previousEndTick: tick,
  endTick: tick,
  previousRemaining: z.number().int().min(0).max(3),
  remaining: z.number().int().min(0).max(3),
});
const kind = z.enum([
  'champion',
  'melee',
  'caster',
  'siege',
  'super',
  'turret',
  'inhibitor',
  'nexus',
  'dummy',
  'monster',
  'ward',
]);
const ability = z.enum(['q', 'w', 'e', 'r', 'd', 'f']);
const order: z.ZodType<Order> = z.custom<Order>(isOrderVal);
const inventorySchema = z
  .array(
    z
      .string()
      .refine((value) => ITEM_ID_SET.has(value))
      .nullable()
  )
  .max(CARRY_QUEST_INVENTORY_SLOTS)
  .refine(
    (items) => items.filter((item) => item === 'chapter').length <= 1,
    'Only one Lost Chapter is ownable'
  )
  .refine(
    (items) => items.filter((item) => item === 'deathcap').length <= 1,
    'Only one Deathcap is ownable'
  )
  .refine(
    (items) => items.filter((item) => item === 'infinity-edge').length <= 1,
    'Only one Infinity Edge is ownable'
  );
const daybreakFrame = z.custom<ZenithPoseFrame>(isDaybreakFrame);
const daybreakRig = z.enum([
  ...Object.keys(MOBILE_CLIP_DURATIONS),
  ...Object.keys(STRUCTURE_ANIMATION_PROFILES),
] as [ImpactRig, ...ImpactRig[]]);
const eclipseRig = z.enum(Object.keys(MOBILE_CLIP_DURATIONS) as [ImpactRig, ...ImpactRig[]]);
const attackRig = z.enum([
  ...new Set([
    ...Object.keys(armorMaterials),
    ...Object.keys(MOBILE_CLIP_DURATIONS),
    ...Object.keys(STRUCTURE_ANIMATION_PROFILES),
  ]),
] as [string, ...string[]]);
const zenithRootFrame = z.custom<ZenithPointFrame>(isZenithRootFrame);
const zenithDashEnd = z.enum(['arrived', 'control', 'target-lost', 'flash', 'death', 'match-end']);
const zenithFlightTicks = Math.ceil(
  (LEONA_SPELLS.e.missile.castRange * TICK_RATE) / LEONA_SPELLS.e.missile.speed
);
const player: z.ZodType<PlayerState> = z
  .strictObject({
    role: z.enum(MATCH_ROLES).nullable(),
    jungle: z
      .strictObject({
        camp: z.enum(RIFT_CAMPS.map((c) => c.id) as [RiftCampId, ...RiftCampId[]]).nullable(),
        cursor: z.number().int().min(0).max(5),
        quietSince: tick,
        observations: z
          .array(
            z.strictObject({
              camp: z.enum(RIFT_CAMPS.map((c) => c.id) as [RiftCampId, ...RiftCampId[]]),
              seenTick: tick,
              retryTick: tick,
            })
          )
          .max(6),
      })
      .nullable(),
    trinket: z.strictObject({
      kind: z.enum(['ward', 'oracle', 'farsight']),
      createdTick: tick,
      charges: z.number().int().min(0).max(WARD_SOURCE.maxCharges),
      rechargeStartTick: tick.nullable(),
      rechargeEndTick: tick.nullable(),
      rechargeDurationTicks: tick.nullable(),
      rechargeStartProgress: z.number().min(0).lt(1),
      cooldownTick: tick,
      order: point.nullable(),
      visuals: z
        .array(
          z.strictObject({
            startTick: tick,
            origin: point,
            facing: z.number(),
            stopTick: tick.nullable(),
            endReason: z.enum(['expired', 'recast', 'match-end']).nullable(),
            childAnchor: z.strictObject({ point, facing: z.number() }).nullable(),
          })
        )
        .max(ORACLE_PRESENTATION_TAIL_TICKS + 2),
      scan: z
        .strictObject({
          startTick: tick,
          endTick: tick,
          radius: nonnegative,
          pulseStartTick: tick.nullable(),
          nextPulseTick: tick,
          echoes: z
            .array(
              z.strictObject({
                targetId: id,
                point,
                facing: z.number(),
                origin: point,
                createdTick: tick,
                endTick: tick,
              })
            )
            .max(1000),
        })
        .nullable(),
    }),
    summoners: z.strictObject({
      d: z.enum(['flash', 'heal', 'smite']),
      f: z.enum(['flash', 'heal', 'smite']),
    }),
    smite: z
      .strictObject({ charges: z.number().int().min(0).max(2), rechargeTick: tick.nullable() })
      .nullable(),
    id,
    gold: nonnegative,
    cs: score,
    kills: tick,
    deaths: tick,
    xp: nonnegative,
    level: z.number().int().min(1).max(ABSOLUTE_MAX_LEVEL),
    observedStats: z.strictObject({
      blue: z
        .strictObject({
          level: z.number().int().min(1).max(ABSOLUTE_MAX_LEVEL),
          cs: score,
          inventory: inventorySchema,
        })
        .nullable(),
      red: z
        .strictObject({
          level: z.number().int().min(1).max(ABSOLUTE_MAX_LEVEL),
          cs: score,
          inventory: inventorySchema,
        })
        .nullable(),
    }),
    revealContributors: z.array(z.strictObject({ sourceId: id, lastRevealTick: tick })).max(10000),
    alphaMarkContributors: z.array(z.strictObject({ sourceId: id, lastMarkTick: tick })).max(10000),
    assists: tick,
    damageContributors: z
      .array(z.strictObject({ sourceId: id, lastDamageTick: tick, creditSourceId: id.optional() }))
      .max(10000),
    supportContributors: z
      .array(z.strictObject({ sourceId: id, lastSupportTick: tick }))
      .max(10000),
    skillPoints: z.number().int().min(0).max(18),
    spellRanks: z.strictObject({
      q: z.number().int().min(0).max(5),
      w: z.number().int().min(0).max(5),
      e: z.number().int().min(0).max(5),
      r: z.number().int().min(0).max(3),
    }),
    cooldowns: z.strictObject({
      q: deadline,
      w: deadline,
      e: deadline,
      r: deadline,
      d: deadline,
      f: deadline,
    }),
    qStacks: z.number().int().min(0).max(4),
    qUntil: deadline,
    qStackExpiry: deadline,
    doubleStrike: z
      .strictObject({
        stacks: z.number().int().min(0).max(3),
        expiresTick: tick,
        strike: z
          .strictObject({
            startTick: tick,
            releaseTick: tick,
            endTick: tick,
            targetId: id,
            damage: nonnegative,
            critical: z.boolean(),
            result: z.enum(['pending', 'hit', 'lost']),
            poseStopTick: tick.nullable(),
          })
          .nullable(),
      })
      .nullable(),
    wujuStyle: z
      .strictObject({
        startTick: tick,
        endTick: tick,
        rank: z.number().int().min(1).max(5),
        pausedTicks: tick,
      })
      .nullable(),
    alphaStrike: z
      .strictObject({
        startTick: tick,
        rank: z.number().int().min(1).max(5),
        origin: point,
        primaryTargetId: id,
        primaryPoint: point,
        nextMarkTick: tick,
        lastTick: tick,
        exitDirection: point.nullable(),
        marks: z
          .array(
            z.strictObject({
              tick,
              targetId: id,
              point,
              damage: nonnegative,
              onHitScale: nonnegative,
              critical: z.boolean(),
              repeatIndex: z.number().int().min(0).max(3),
              result: z.enum(['pending', 'hit', 'lost']),
            })
          )
          .max(4),
        reappearTick: tick.nullable(),
        endTick: tick.nullable(),
        returnPoint: point.nullable(),
        stopReason: z.enum(['complete', 'lost']).nullable(),
        resumeOrder: order.nullable(),
      })
      .nullable(),
    meditateAudio: z
      .array(
        z.strictObject({
          startTick: tick,
          endTick: tick,
          rank: z.number().int().min(1).max(5),
          origin: point,
          castAudience: uniqueAudience,
          stop: z
            .strictObject({
              tick,
              reason: z.enum(['complete', 'order', 'control', 'mana', 'death', 'victory']),
              point,
              audience: uniqueAudience,
            })
            .nullable(),
        })
      )
      .max(1000),
    meditateBuffVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          endTick: tick,
          rank: z.number().int().min(1).max(5),
          audience: uniqueAudience,
          stopTick: tick.nullable(),
          stopReason: z
            .enum(['complete', 'order', 'control', 'mana', 'death', 'victory'])
            .nullable(),
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(MEDITATE_BUFF_MAX_HISTORY_TICKS),
        })
      )
      .max(1000),
    meditateCastVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(MEDITATE_CAST_HISTORY_TICKS),
        })
      )
      .max(1000),
    swordGlowVisuals: z
      .array(
        z.strictObject({
          castTick: tick,
          condition: z.union([z.literal(0), z.literal(1)]),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(SWORD_GLOW_TAIL_TICKS),
        })
      )
      .max(1000),
    meditateDamageVisuals: z
      .array(
        z.strictObject({
          castTick: tick,
          tick,
          rank: z.number().int().min(1).max(5),
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(MEDITATE_DAMAGE_HISTORY_TICKS),
        })
      )
      .max(MEDITATE_DAMAGE_HISTORY_TICKS),
    highlanderKillVisuals: z
      .array(
        z.strictObject({
          castTick: tick,
          tick,
          extensionIndex: z.number().int().min(1),
          victimId: id,
          victimTeam: z.enum(['blue', 'red']),
          rank: z.number().int().min(1).max(3),
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(HIGHLANDER_KILL_HISTORY_TICKS),
        })
      )
      .max(1000),
    highlanderCastVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(3),
          origin: point,
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(HIGHLANDER_CAST_HISTORY_TICKS),
        })
      )
      .max(1000),
    alphaCastVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          origin: point,
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(ALPHA_CAST_HISTORY_TICKS),
        })
      )
      .max(1000),
    alphaEndVisuals: z
      .array(
        z.strictObject({
          castTick: tick,
          startTick: tick,
          markCount: z.number().int().min(0).max(4),
          stopReason: z.enum(['complete', 'lost']),
          rank: z.number().int().min(1).max(5),
          point,
          audience: uniqueAudience,
          detachedTick: tick.nullable(),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(ALPHA_END_HISTORY_TICKS),
        })
      )
      .max(1000),
    alphaContactVisuals: z
      .array(
        z.strictObject({
          castTick: tick,
          rank: z.number().int().min(1).max(5),
          markIndex: z.number().int().min(0).max(3),
          markTick: tick,
          repeatIndex: z.number().int().min(0).max(3),
          critical: z.boolean(),
          tick,
          targetId: id,
          targetTeam: faction,
          targetKind: kind,
          point,
          audience: uniqueAudience,
          radius: z.number().positive(),
          facing: z.number(),
          detachedTick: tick.nullable(),
          frames: z
            .array(z.strictObject({ tick, point, audience: uniqueAudience }))
            .min(1)
            .max(ALPHA_CONTACT_HISTORY_TICKS),
        })
      )
      .max(1000),
    alphaAudio: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          primaryTargetId: id,
          primaryTargetTeam: faction,
          origin: point,
          castAudience: uniqueAudience,
          contacts: z
            .array(
              z.strictObject({
                tick,
                markTick: tick,
                markIndex: z.number().int().min(0).max(3),
                repeatIndex: z.number().int().min(0).max(3),
                targetId: id,
                targetTeam: faction,
                point,
                audience: uniqueAudience,
              })
            )
            .max(4),
        })
      )
      .max(1000),
    highlander: z
      .strictObject({
        startTick: tick,
        endTick: tick,
        rank: z.number().int().min(1).max(3),
        pausedTicks: tick,
        extensionCount: tick,
        takedownsAtCast: tick,
        lastExtensionTick: tick.nullable(),
      })
      .nullable(),
    wujuStyleAudio: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          origin: point,
          castAudience: uniqueAudience,
          stop: z
            .strictObject({
              tick,
              reason: z.enum(['expired', 'death', 'victory', 'recast']),
              endTick: tick,
              pausedTicks: tick,
              point,
              audience: uniqueAudience,
            })
            .nullable(),
        })
      )
      .max(1000),
    highlanderAudio: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(3),
          takedownsAtCast: tick,
          origin: point,
          castAudience: uniqueAudience,
          stop: z
            .strictObject({
              tick,
              reason: z.enum(['expired', 'death', 'match-end', 'recast']),
              endTick: tick,
              pausedTicks: tick,
              extensionCount: tick,
              point,
              audience: uniqueAudience,
            })
            .nullable(),
        })
      )
      .max(1000),
    meditate: z
      .strictObject({
        startTick: tick,
        endTick: tick,
        rank: z.number().int().min(1).max(5),
        power: nonnegative,
        lastTick: tick,
        nextHealTick: tick,
        nextStackTick: tick,
        stopTick: tick.nullable(),
        stopReason: z.enum(['complete', 'order', 'control', 'mana']).nullable(),
      })
      .nullable(),
    garenRReveal: z.strictObject({ targetId: id, startTick: tick, endTick: tick }).nullable(),
    garenRVisual: z
      .strictObject({
        startTick: tick,
        targetId: id,
        facing: z.number().finite(),
        point,
        releaseTick: tick.nullable(),
        stopTick: tick.nullable(),
        killed: z.boolean(),
      })
      .nullable(),
    garenEVisual: z
      .strictObject({ startTick: tick, stopTick: tick.nullable(), facing: z.number().finite() })
      .nullable(),
    garenE: z
      .strictObject({
        startTick: tick,
        endTick: tick,
        rank: z.number().int().min(1).max(5),
        strikes: z.number().int().min(7).max(9),
        completedStrikes: z.number().int().min(0).max(8),
        cooldownTicks: tick,
        hits: z
          .array(z.strictObject({ targetId: id, count: z.number().int().min(1).max(9) }))
          .max(10000),
      })
      .nullable(),
    leonaDeathVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          point,
          audience: uniqueAudience,
        })
      )
      .max(1),
    leonaAAVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          releaseTick: tick,
          endTick: tick,
          kind: z.enum(['attack1', 'attack2', 'crit', 'spell2_attack']),
          critical: z.boolean(),
          eclipse: z.boolean(),
          targetId: id,
          targetTeam: faction,
          targetRig: attackRig.nullable(),
          castAudience: uniqueAudience,
          cancelTick: tick.nullable(),
          stopTick: tick.nullable(),
          endReason: z
            .enum(['complete', 'order', 'target-lost', 'action', 'recast', 'death', 'match-end'])
            .nullable(),
          detachedTick: tick.nullable(),
          frames: z.array(savedPoseFrame).min(1).max(LEONA_AA_CAST_TICKS),
          impact: z
            .strictObject({
              tick,
              point,
              material: z.enum(['Flesh', 'Metal', 'Stone', 'Wood']),
              audience: uniqueAudience,
              facing: z.number(),
              radius: nonnegative,
              targetTransform: mat16.nullable(),
              detachedTick: tick.nullable(),
              contactFrame: daybreakFrame,
              frames: z.array(daybreakFrame).min(1).max(LEONA_AA_HIT_TICKS),
            })
            .nullable(),
        })
      )
      .max(1000),
    passiveTrailVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          releaseTick: tick,
          endTick: tick,
          targetId: id,
          targetTeam: z.enum(['blue', 'red', 'neutral']),
          stopTick: tick.nullable(),
          events: z.tuple([z.boolean().nullable(), z.boolean().nullable()]),
          frames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .min(1)
            .max(PASSIVE_TRAIL_HISTORY_TICKS),
        })
      )
      .max(1000),
    masterYiAAAudio: z
      .array(
        z.strictObject({
          startTick: tick,
          trailFrames: z
            .array(
              z.strictObject({
                tick,
                endTick: tick,
                x: z.number(),
                y: z.number(),
                facing: z.number(),
                audience: uniqueAudience,
              })
            )
            .max(PRIMARY_TRAIL_HISTORY_TICKS),
          releaseTick: tick,
          endTick: tick,
          kind: z.enum(['attack1', 'attack2', 'crit']),
          targetId: id,
          targetTeam: z.enum(['blue', 'red', 'neutral']),
          targetRig: attackRig.nullable(),
          origin: point,
          castAudience: uniqueAudience,
          cancelTick: tick.nullable(),
          impact: z
            .strictObject({
              tick,
              point,
              facing: z.number(),
              radius: nonnegative,
              targetTransform: mat16.nullable(),
              detachedTick: tick.nullable(),
              frames: strictArray(1, PRIMARY_HIT_HISTORY_TICKS, isDaybreakFrame),
              material: z.enum(['Flesh', 'Metal', 'Stone', 'Wood']),
              audience: uniqueAudience,
            })
            .nullable(),
        })
      )
      .max(1000),
    garenAAVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          releaseTick: tick,
          endTick: tick,
          kind: z.enum(['attack1', 'attack2', 'crit']),
          targetId: id,
          targetTeam: z.enum(['blue', 'red', 'neutral']),
          targetRig: attackRig.nullable(),
          origin: point,
          castAudience: uniqueAudience,
          cancelTick: tick.nullable(),
          poseStopTick: tick.nullable(),
          poseStopReason: z
            .enum(['complete', 'order', 'target-lost', 'action', 'recast', 'death', 'match-end'])
            .nullable(),
          frames: strictArray(1, 10000, isSavedPoseFrame),
          impact: z
            .strictObject({
              tick,
              point,
              material: z.enum(['Flesh', 'Metal', 'Stone', 'Wood']),
              facing: z.number(),
              radius: nonnegative,
              targetTransform: mat16.nullable(),
              detachedTick: tick.nullable(),
              frames: strictArray(1, GAREN_AA_HIT_HISTORY_TICKS, isDaybreakFrame),
              audience: uniqueAudience,
            })
            .nullable(),
        })
      )
      .max(10000),
    garenPassiveReadyTick: tick,
    garenPassiveVisuals: z
      .array(
        z.strictObject({ startTick: tick, stopTick: tick.nullable(), point: point.nullable() })
      )
      .max(GAREN_PASSIVE_HISTORY_TICKS),
    garenCourageStacks: z
      .number()
      .int()
      .min(0)
      .max(Math.ceil(GAREN_W.maxResistGain / GAREN_W.resistGainPerStack)),
    garenWVisual: z
      .strictObject({
        startTick: tick,
        stopTick: tick.nullable(),
        endReason: z.enum(['expired', 'death', 'match-end']).nullable(),
      })
      .nullable(),
    garenWDeflects: z
      .array(z.strictObject({ tick, castTick: tick }))
      .max(GAREN_W_DEFLECT_TAIL_TICKS),
    garenW: z
      .strictObject({
        startTick: tick,
        rank: z.number().int().min(1).max(5),
        upfrontUntil: tick,
        defenseUntil: tick,
      })
      .nullable(),
    leonaR: z
      .strictObject({
        startTick: tick,
        releaseTick: tick,
        impactTick: tick,
        released: z.boolean(),
        rank: z.number().int().min(1).max(3),
        origin: point,
        point,
        damage: nonnegative,
      })
      .nullable(),
    leonaRVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(3),
          radius: z.number().positive(),
          point,
          castFrame: zenithRootFrame,
          areaAudience: uniqueAudience,
          release: zenithRootFrame.nullable(),
          endTick: tick.nullable(),
          endReason: z.enum(['impact', 'death', 'match-end']).nullable(),
          death: z
            .strictObject({
              tick,
              level: z.number().int().min(1).max(MAX_LEVEL),
              respawnTick: tick,
              frame: daybreakFrame,
            })
            .nullable(),
          frames: strictArray(1, solarTiming.bounds.sourceWindow, isSolarPoseFrame),
          impact: z
            .strictObject({
              tick,
              audience: uniqueAudience,
              contacts: z
                .array(
                  z.strictObject({
                    targetId: id,
                    targetKind: z.enum([
                      'champion',
                      'melee',
                      'caster',
                      'siege',
                      'super',
                      'dummy',
                      'monster',
                    ]),
                    targetTeam: faction,
                    targetRig: eclipseRig.nullable(),
                    radius: z.number().positive(),
                    center: z.boolean(),
                    point,
                    audience: uniqueAudience,
                    detachedTick: tick.nullable(),
                    frames: strictArray(1, solarTiming.bounds.contact, isDaybreakFrame),
                  })
                )
                .max(1000),
            })
            .nullable(),
        })
      )
      .max(solarTiming.bounds.history + LEONA_COMBAT_POLICY.solarImpactTicks + 2),
    leonaEWindup: z
      .strictObject({
        startTick: tick,
        releaseTick: tick,
        rank: z.number().int().min(1).max(5),
        origin: point,
        direction: point,
        damage: nonnegative,
      })
      .nullable(),
    leonaDash: z.strictObject({ castTick: tick, startTick: tick, targetId: id }).nullable(),
    leonaEVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          radius: z.number().positive(),
          direction: point,
          castFrame: zenithRootFrame,
          endTick: tick.nullable(),
          endReason: z
            .enum(['range', 'arrived', 'control', 'target-lost', 'flash', 'death', 'match-end'])
            .nullable(),
          death: z
            .strictObject({
              tick,
              level: z.number().int().min(1).max(MAX_LEVEL),
              respawnTick: tick,
              frame: zenithRootFrame,
            })
            .nullable(),
          frames: strictArray(1, zenithTiming.bounds.sourceWindow, isZenithRootFrame),
          flight: z
            .strictObject({
              id,
              startTick: tick,
              origin: point,
              audience: uniqueAudience,
              stopTick: tick.nullable(),
              endReason: z.enum(['range', 'match-end']).nullable(),
              frames: strictArray(1, zenithFlightTicks, isZenithFlightFrame),
              contacts: z
                .array(
                  z.strictObject({
                    tick,
                    fraction: z.number().min(0).max(1),
                    point,
                    targetId: id,
                    targetKind: z.enum([
                      'champion',
                      'melee',
                      'caster',
                      'siege',
                      'super',
                      'dummy',
                      'monster',
                    ]),
                    targetTeam: faction,
                    targetRig: eclipseRig.nullable(),
                    radius: z.number().positive(),
                    audience: uniqueAudience,
                    detachedTick: tick.nullable(),
                    frames: strictArray(1, zenithTiming.bounds.contact, isDaybreakFrame),
                  })
                )
                .max(10000),
            })
            .nullable(),
          dash: z
            .strictObject({
              startTick: tick,
              targetId: id,
              startFrame: zenithRootFrame,
              stopTick: tick.nullable(),
              endReason: zenithDashEnd.nullable(),
              stopFrame: zenithRootFrame.nullable(),
              stopCause: z
                .strictObject({
                  attemptPoint: point,
                  rootUntil: deadline,
                  stunUntil: deadline,
                  charmUntil: deadline.optional(),
                  targetAlive: z.boolean(),
                  targetPoint: point.nullable(),
                  targetRadius: z.number().positive(),
                })
                .nullable(),
            })
            .nullable(),
          arrival: z
            .strictObject({
              tick,
              detachedTick: tick.nullable(),
              frames: strictArray(1, zenithTiming.bounds.arrival, isDaybreakFrame),
            })
            .nullable(),
        })
      )
      .max(zenithTiming.bounds.history + 2),
    leonaW: z
      .strictObject({
        startTick: tick,
        rank: z.number().int().min(1).max(5),
        detonationTick: tick,
        endTick: tick,
        detonated: z.boolean(),
      })
      .nullable(),
    leonaQVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          stopTick: tick.nullable(),
          endReason: z.enum(['consumed', 'expired', 'recast', 'death', 'match-end']).nullable(),
          detachedTick: tick.nullable(),
          attackStarts: z.array(tick).max(LEONA_COMBAT_POLICY.attackWindowTicks),
          frames: strictArray(
            1,
            LEONA_COMBAT_POLICY.attackWindowTicks + LEONA_Q_CAST_TAIL_TICKS,
            isDaybreakFrame
          ),
          impact: z
            .strictObject({
              tick,
              attackStartTick: tick,
              targetId: id,
              targetTeam: faction,
              targetRig: daybreakRig.nullable(),
              audience: uniqueAudience,
              targetTransform: mat16.nullable(),
              radius: z.number().positive(),
              detachedTick: tick.nullable(),
              frames: strictArray(1, LEONA_Q_HIT_HISTORY_TICKS, isDaybreakFrame),
            })
            .nullable(),
        })
      )
      .max(1000),
    leonaWVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          radius: z.number().positive(),
          stopTick: tick.nullable(),
          endReason: z.enum(['miss', 'expired', 'recast', 'death', 'match-end']).nullable(),
          detachedTick: tick.nullable(),
          frames: strictArray(
            1,
            2 * LEONA_COMBAT_POLICY.eclipseDurationTicks +
              Math.max(eclipseTiming.initialTailTicks, eclipseTiming.extendedTailTicks),
            isDaybreakFrame
          ),
          detonation: z
            .strictObject({
              tick,
              result: z.enum(['hit', 'miss']),
              point,
              facing: z.number(),
              radius: z.number().positive(),
              audience: uniqueAudience,
              contacts: z
                .array(
                  z.strictObject({
                    targetId: id,
                    targetKind: z.enum([
                      'champion',
                      'melee',
                      'caster',
                      'siege',
                      'super',
                      'dummy',
                      'monster',
                    ]),
                    targetTeam: faction,
                    targetRig: eclipseRig.nullable(),
                    radius: z.number().positive(),
                    audience: uniqueAudience,
                    detachedTick: tick.nullable(),
                    frames: strictArray(1, eclipseTiming.targetHistoryTicks, isDaybreakFrame),
                  })
                )
                .max(1000),
            })
            .nullable(),
        })
      )
      .max(1000),
    leonaQ: z
      .strictObject({ startTick: tick, rank: z.number().int().min(1).max(5), endTick: tick })
      .nullable(),
    garenQ: z
      .strictObject({
        startTick: tick,
        rank: z.number().int().min(1).max(5),
        attackUntil: tick,
        speedUntil: tick,
        consumed: z.boolean(),
      })
      .nullable(),
    garenQVisuals: z
      .array(
        z.strictObject({
          startTick: tick,
          rank: z.number().int().min(1).max(5),
          stopTick: tick.nullable(),
          endReason: z.enum(['consumed', 'expired', 'death', 'match-end', 'recast']).nullable(),
          attacks: z
            .array(
              z.strictObject({
                startTick: tick,
                releaseTick: tick,
                endTick: tick,
                targetId: id,
                origin: point,
                facing: z.number(),
                stopTick: tick.nullable(),
                endReason: z
                  .enum([
                    'complete',
                    'target-lost',
                    'death',
                    'match-end',
                    'recast',
                    'order',
                    'action',
                  ])
                  .nullable(),
                impact: z.strictObject({ tick, point, facing: z.number() }).nullable(),
                landing: z.strictObject({ tick, point, facing: z.number() }).nullable(),
                silenceEndTick: tick.nullable(),
              })
            )
            .max(Math.round(GAREN_Q.attackWindowSeconds * TICK_RATE)),
        })
      )
      .max(Math.round(GAREN_Q.attackWindowSeconds * TICK_RATE) + GAREN_Q_AUDIO_TAIL_TICKS),
    eCharges: z.number().int().min(0).max(ASHE_E.maximumCharges),
    eRechargeTick: tick.nullable(),
    eRechargeDurationTicks: tick.refine((value) => rechargeDurations.has(value)),
    recallEnd: deadline.nullable(),
    enlighten: z
      .strictObject({ startTick: tick, endTick: tick, totalMana: z.number().positive() })
      .nullable(),
    blueBuff: z.strictObject({ startTick: tick, endTick: tick, nextRegenTick: tick }).nullable(),
    redBuff: z.strictObject({ startTick: tick, endTick: tick, nextRegenTick: tick }).nullable(),
    redBuffHealReadyTick: tick,
    castAnimation: z
      .strictObject({ ability: z.enum(['q', 'w', 'e', 'r']), startTick: tick })
      .nullable(),
    pendingCast: z
      .strictObject({
        targetId: id.optional(),
        ability: z.enum(['q', 'w', 'e', 'r']),
        origin: point.optional(),
        rank: z.number().int().min(1).max(5),
        startTick: tick,
        releaseTick: tick,
        point,
        damage: nonnegative,
        shield: z.number().positive().optional(),
        detonateRequested: z.boolean().optional(),
      })
      .refine(
        (c) => (c.ability !== 'r' || c.rank <= 3) && c.releaseTick > c.startTick,
        'Invalid spell windup'
      )
      .nullable(),
    inventory: inventorySchema,
    roleQuest: z
      .strictObject({
        role: z.enum(MATCH_ROLES),
        progress: nonnegative,
        target: z.number().positive(),
        completedTick: tick.nullable(),
        charges: z.number().int().min(0).max(5),
        nextChargeTick: tick,
      })
      .optional(),
    runeState: z
      .strictObject({
        loadout: z.strictObject({
          keystone: z.enum(KEYSTONE_IDS),
          secondary: z.enum(SECONDARY_RUNE_IDS),
          shards: z.strictObject({
            offense: z.enum(OFFENSE_SHARD_IDS),
            flex: z.enum(FLEX_SHARD_IDS),
            defense: z.enum(DEFENSE_SHARD_IDS),
          }),
        }),
        ptaTargetId: id.nullable(),
        ptaStacks: z.number().int().min(0).max(3),
        ptaLastHitTick: tick,
        ptaReadyTick: tick,
        conquerorStacks: z.number().int().min(0).max(12),
        conquerorEndTick: tick,
        electrocuteTargetId: id.nullable(),
        electrocuteHits: z.number().int().min(0).max(3),
        electrocuteWindowEndTick: tick,
        electrocuteReadyTick: tick,
        cometReadyTick: tick,
        graspCombatSinceTick: tick.nullable(),
        graspLastCombatTick: tick,
        graspReady: z.boolean(),
        graspPermanentHp: nonnegative,
        firstStrikeReadyTick: tick,
        firstStrikeActiveUntil: tick,
        firstStrikeCombatLockTick: tick,
        alacrityStacks: z.number().int().min(0).max(10),
        bonePlatingReadyTick: tick,
        bonePlatingActiveUntil: tick,
        bonePlatingCharges: z.number().int().min(0).max(3),
        appliedScalingHp: nonnegative,
      })
      .optional(),
    itemState: z
      .strictObject({
        slotStacks: z.record(z.string(), z.number().int().min(1).max(5)),
        activeCooldowns: z.record(z.string(), tick),
        potionEndTick: tick,
        spellbladeUntilTick: tick,
        spellbladeReadyTick: tick,
        spellbladeTier: z.enum(['sheen', 'triforce']).nullable(),
        krakenStacks: z.number().int().min(0).max(3),
        ludensReadyTick: tick,
        lifelineReadyTick: tick,
        youmuusUntilTick: tick,
        stasisUntilTick: tick,
        undoHistory: z
          .array(
            z.strictObject({
              kind: z.enum(['buy', 'sell']),
              goldBefore: nonnegative,
              inventoryBefore: inventorySchema,
              stackCountsBefore: z.record(z.string(), z.number().int().min(1).max(5)),
              armorBefore: z.number(),
              magicResistBefore: z.number(),
              damageBefore: z.number(),
              maxHpBefore: z.number().positive(),
              hpBefore: nonnegative,
              maxManaBefore: nonnegative,
              manaBefore: nonnegative,
              speedBefore: nonnegative,
              companionAddedOwnerId: id.nullable(),
            })
          )
          .max(10),
      })
      .optional(),
    original: z
      .strictObject({
        hits: z.number().int().min(0).max(2),
        hitExpiry: tick,
        casts: z
          .array(
            z.strictObject({
              slot: z.enum(ORIGINAL_SLOTS),
              rank: z.number().int().min(1).max(5),
              origin: point,
              point,
              startTick: tick,
              releaseTick: tick,
              phase: z.enum(['windup', 'impact', 'cancelled']),
            })
          )
          .max(6),
      })
      .optional(),
    darius: z
      .strictObject({
        noxianMightUntil: tick,
        qWindupEndTick: tick.nullable(),
        qRank: z.number().int().min(1).max(5),
        wEmpoweredUntil: tick,
        wRank: z.number().int().min(1).max(5),
        rResetUntil: tick,
      })
      .optional(),
    vi: z
      .strictObject({
        blastShieldReadyTick: tick,
        qDash: z
          .strictObject({
            origin: point,
            destination: point,
            speed: z.number().positive(),
            rank: z.number().int().min(1).max(5),
            hitIds: z.array(id).max(200),
          })
          .nullable(),
        dentingTargetId: id.nullable(),
        dentingStacks: z.number().int().min(0).max(3),
        dentingAsUntil: tick,
        eEmpoweredUntil: tick,
        eRank: z.number().int().min(1).max(5),
        rDash: z
          .strictObject({
            targetId: id,
            rank: z.number().int().min(1).max(3),
            speed: z.number().positive(),
            knockasideIds: z.array(id).max(20).optional(),
          })
          .nullable(),
      })
      .optional(),
    ezreal: z
      .strictObject({
        risingStacks: z.number().int().min(0).max(5),
        risingUntil: tick,
        rChannel: z
          .strictObject({
            endTick: tick,
            direction: point,
            rank: z.number().int().min(1).max(3),
          })
          .nullable(),
      })
      .optional(),
    morgana: z
      .strictObject({
        shackles: z
          .strictObject({
            endTick: tick,
            rank: z.number().int().min(1).max(3),
            targetIds: z.array(id).max(10),
          })
          .nullable(),
      })
      .optional(),
  })
  .refine(
    (p) =>
      p.level <= maxChampionLevelForQuest(p.roleQuest) &&
      p.inventory.length <= maxInventorySlotsForQuest(p.roleQuest),
    'Champion level or inventory exceeds current Role Quest capacity'
  )
  .refine(
    (p) =>
      Object.values(p.observedStats).every(
        (stats) =>
          stats === null ||
          (stats.level <= p.level &&
            stats.cs <= p.cs &&
            stats.inventory.length <= maxInventorySlotsForQuest(p.roleQuest))
      ),
    'Observed stats cannot exceed current stats'
  )
  .refine(
    (p) => p.spellRanks.e > 0 || p.eRechargeTick === null,
    'Unlearned Hawkshot cannot recharge'
  )
  .refine(
    (p) => p.spellRanks.q > 0 || (p.qUntil === 0 && p.qStacks === 0),
    'Unlearned Focus cannot be active'
  );
const projectile: z.ZodType<Projectile> = z
  .strictObject({
    id,
    source: id,
    team: faction,
    type: z.enum([
      'attack',
      'volley',
      'ultimate',
      'hawkshot',
      'binding',
      'prismatic',
      'zenith',
      'charm',
    ]),
    zenith: z
      .strictObject({
        castTick: tick,
        rank: z.number().int().min(1).max(5),
        hits: z.array(id).max(10000),
        lastChampionId: id.nullable(),
      })
      .optional(),
    prismatic: z
      .strictObject({
        phase: z.enum(['out', 'return']),
        castTick: tick,
        shield: z.number().positive(),
        hitsOut: z.array(id).max(10000),
        hitsReturn: z.array(id).max(10000),
        returnPoint: point.optional(),
      })
      .optional(),
    charmRank: z.number().int().min(1).max(5).optional(),
    bindingHits: z.array(id).max(1).optional(),
    bindingAudioVariant: z.union([z.literal(0), z.literal(1)]).optional(),
    x: z.number(),
    y: z.number(),
    previous: point,
    direction: point,
    target: id.nullable(),
    damage: nonnegative,
    speed: nonnegative,
    radius: nonnegative,
    remaining: nonnegative,
    volleyId: id.nullable(),
    empowered: z.boolean().optional(),
    critical: z.literal(true).optional(),
    flurryShot: z.number().int().min(0).max(4).optional(),
    launchTick: tick.optional(),
    origin: point.optional(),
  })
  .refine(
    (p) =>
      p.type === 'zenith'
        ? p.zenith !== undefined &&
          p.target === null &&
          p.volleyId === null &&
          p.origin !== undefined &&
          p.launchTick !== undefined
        : p.zenith === undefined,
    'Invalid Zenith flight'
  )
  .refine((p) => (p.type === 'charm') === (p.charmRank !== undefined), 'Invalid Charm ownership')
  .refine((p) => !p.critical || p.type === 'attack', 'Invalid critical projectile')
  .refine(
    (p) =>
      p.type === 'binding'
        ? p.bindingHits !== undefined &&
          p.bindingAudioVariant !== undefined &&
          p.target === null &&
          p.volleyId === null
        : p.bindingHits === undefined && p.bindingAudioVariant === undefined,
    'Invalid binding hit history'
  )
  .refine(
    (p) =>
      p.type === 'prismatic'
        ? p.prismatic !== undefined &&
          p.target === null &&
          p.volleyId === null &&
          p.damage === 0 &&
          p.origin !== undefined &&
          p.launchTick !== undefined &&
          p.radius === LUX_W.radius
        : p.prismatic === undefined,
    'Invalid prismatic flight'
  )
  .refine(
    (p) => p.type !== 'hawkshot' || (p.launchTick !== undefined && p.origin !== undefined),
    'Hawkshot lacks launch state'
  )
  .refine(
    (p) => p.empowered === undefined || p.type === 'attack',
    'Only attacks may carry empowerment'
  )
  .refine(
    (p) =>
      p.flurryShot === undefined ||
      (p.type === 'attack' && p.empowered === true && p.launchTick !== undefined),
    'Invalid flurry arrow'
  );
const command: z.ZodType<Command> = z.discriminatedUnion('type', [
  z.strictObject({ type: z.literal('order'), unit: id, order }),
  z.strictObject({ type: z.literal('cast'), unit: id, ability, point, targetId: id.optional() }),
  z.strictObject({ type: z.literal('ward'), unit: id, point }),
  z.strictObject({ type: z.literal('oracle'), unit: id }),
  z.strictObject({ type: z.literal('recall'), unit: id }),
  z.strictObject({ type: z.literal('learn'), unit: id, ability: z.enum(['q', 'w', 'e', 'r']) }),
]);
const luxTargetVisual = (historyTicks: number) =>
  z.strictObject({
    id,
    sourceId: id,
    targetId: id,
    team,
    startTick: tick,
    critical: z.boolean(),
    detachedTick: tick.nullable(),
    targetRig: z
      .enum([
        ...Object.keys(MOBILE_CLIP_DURATIONS),
        ...Object.keys(STRUCTURE_ANIMATION_PROFILES),
      ] as [ImpactRig, ...ImpactRig[]])
      .nullable(),
    targetTransform: mat16.nullable(),
    frames: strictArray(1, historyTicks, isSavedPoseFrame),
  });
const baronAudience = z.custom<Team[]>(isOrderedAudience);
const baronContact = z.strictObject({
  startTick: tick,
  point,
  targetTeam: team,
  targetRadius: z.number().positive(),
  targetRig: z.enum(Object.keys(MOBILE_CLIP_DURATIONS) as [ImpactRig, ...ImpactRig[]]).nullable(),
  detachedTick: tick.nullable(),
  frames: strictArray(
    1,
    Math.max(BARON_ATTACK_HIT_HISTORY_TICKS, BARON_BASIC_CAST_TICKS),
    isBaronPoseFrame
  ),
});
const teamPlan = z.strictObject({
  nextThinkTick: tick,
  assignments: z
    .array(
      z.strictObject({
        unitId: id,
        kind: z.enum([
          'defend',
          'push',
          'gank',
          'river',
          'advance',
          'baron-rally',
          'baron',
          'epic-rally',
          'epic',
        ]),
        targetId: id,
        point,
        issuedTick: tick,
        observedTick: tick,
        expiresTick: tick,
        score: z.number().positive().max(10000),
      })
    )
    .max(5),
});

const legacyJungleCamp = z.strictObject({
  id: z.enum([
    'order-gromp',
    'chaos-gromp',
    'order-blue',
    'chaos-blue',
    'order-red',
    'chaos-red',
    'order-wolves',
    'chaos-wolves',
    'order-raptors',
    'chaos-raptors',
    'order-krugs',
    'chaos-krugs',
  ]),
  unitIds: z.array(id.nullable()).min(1).max(maxCampMembers),
  cleanupTicks: z.array(tick.nullable()).min(1).max(maxCampMembers),
  nextSpawnTick: tick.nullable(),
  splitWaves: z
    .array(
      z.strictObject({
        parentSlot: z.number().int().min(0).max(1),
        parentId: id,
        deathTick: tick,
        readyTick: tick,
        point,
        facing: z.number().min(-Math.PI).max(Math.PI),
        targetId: id.nullable(),
        status: z.enum(['pending', 'spawned', 'cancelled']),
      })
    )
    .max(2),
});
const snapshot = z.strictObject({
  companions: z
    .array(
      z.strictObject({
        passive: z
          .discriminatedUnion('kind', [
            z.strictObject({
              kind: z.literal('gustwalker'),
              lastBrushTick: tick.nullable(),
              killTick: tick.nullable(),
            }),
            z.strictObject({ kind: z.literal('mosstomper'), rechargeTick: tick.nullable() }),
            z.strictObject({
              kind: z.literal('scorchclaw'),
              stacks: z.number().int().min(0).max(100),
              nextStackTick: tick,
            }),
          ])
          .nullable(),
        ownerId: id,
        acquisition: z.discriminatedUnion('kind', [
          z.strictObject({ kind: z.literal('fixture') }),
          z.strictObject({ kind: z.literal('purchase'), consumedTick: tick.nullable() }),
        ]),
        kind: z.enum(['gustwalker', 'scorchclaw', 'mosstomper']),
        createdTick: tick,
        x: z.number().finite(),
        y: z.number().finite(),
        previous: point,
        facing: z.number().finite(),
        fed: z.number().int().min(0).max(35),
        bonusTreats: z.number().int().min(0).max(5),
        nextTreatTick: tick.nullable(),
        firstMonsterDone: z.boolean(),
        firstEvolvedTick: tick.nullable(),
        fullGrownTick: tick.nullable(),
        targetId: id.nullable(),
        activeUntil: deadline,
        nextStrikeTick: deadline,
        releaseTick: tick.nullable(),
        pose: z.strictObject({
          action: z.enum(['spawn', 'idle', 'run', 'attack', 'heal', 'smite', 'transform']),
          startTick: tick,
        }),
        path: z.array(point).max(10000),
        nextPathTick: deadline,
      })
    )
    .max(10),
  version: z.literal(SNAPSHOT_VERSION),
  botDifficulty: z.enum(['intro', 'standard']).optional().default('standard'),
  encounter: z.enum(['gromp', 'baron']).nullable(),
  riftBaron: z
    .strictObject({
      unitId: id.nullable(),
      lastClear: z.strictObject({ tick, team: team.nullable() }).nullable(),
      holders: z.array(id).max(5),
    })
    .nullable()
    .optional()
    .transform((v) => v ?? null),
  riftObjectives: z
    .strictObject({
      dragon: z.strictObject({
        unitId: id.nullable(),
        activeKind: z.enum([...DRAGON_ELEMENTS, 'elder']).nullable(),
        nextElement: z.enum(DRAGON_ELEMENTS),
        seenInitialElements: z.array(z.enum(DRAGON_ELEMENTS)).min(1).max(6),
        lockedRiftElement: z.enum(DRAGON_ELEMENTS).nullable(),
        nextReadyTick: tick,
        lastClear: z
          .strictObject({
            tick,
            team: team.nullable(),
            kind: z.enum([...DRAGON_ELEMENTS, 'elder']),
          })
          .nullable(),
        stacks: z.strictObject({
          blue: z.array(z.enum(DRAGON_ELEMENTS)).max(20),
          red: z.array(z.enum(DRAGON_ELEMENTS)).max(20),
        }),
        soulTeam: team.nullable(),
        soulElement: z.enum(DRAGON_ELEMENTS).nullable(),
        elderBuff: z
          .strictObject({
            team,
            endTick: tick,
            holders: z.array(id).max(5),
          })
          .nullable(),
        soulCooldowns: z.record(z.string(), tick),
        cloudUltBurstUntil: z.record(z.string(), tick),
      }),
      voidgrubs: z.strictObject({
        unitIds: z.array(id).max(6),
        spawnsCompleted: z.number().int().min(0).max(4),
        nextReadyTick: tick.nullable(),
        stacks: z.strictObject({
          blue: z.number().int().min(0).max(12),
          red: z.number().int().min(0).max(12),
        }),
        miteCooldowns: z.record(z.string(), tick).optional(),
      }),
      herald: z.strictObject({
        unitId: id.nullable(),
        spawned: z.boolean(),
        clearedTick: tick.nullable(),
        chargeHolder: z
          .strictObject({
            unitId: id,
            team,
            endTick: tick,
          })
          .nullable(),
        summonedUnitId: id.nullable().optional(),
      }),
    })
    .nullable()
    .optional()
    .transform((v) => v ?? null),
  activeComets: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        origin: point,
        target: point,
        launchTick: tick,
        impactTick: tick,
        damage: z.number().positive(),
      })
    )
    .max(200)
    .optional(),
  m6Missiles: z
    .array(
      z.strictObject({
        id,
        kind: z.enum(['ezreal-q', 'ezreal-w', 'ezreal-r', 'morgana-q']),
        sourceId: id,
        team,
        x: z.number(),
        y: z.number(),
        previous: point,
        direction: point,
        speed: z.number().positive(),
        radius: z.number().positive(),
        remaining: nonnegative,
        rank: z.number().int().min(1).max(5),
        damage: nonnegative,
        hitIds: z.array(id).max(500),
      })
    )
    .max(500)
    .optional(),
  morganaPools: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        x: z.number(),
        y: z.number(),
        radius: z.number().positive(),
        rank: z.number().int().min(1).max(5),
        startTick: tick,
        endTick: tick,
        nextTick: tick,
      })
    )
    .max(100)
    .optional(),
  pendingWards: z
    .array(
      z.strictObject({
        ownerId: id,
        team,
        point,
        origin: point,
        startTick: tick,
        readyTick: tick,
        lifeTicks: deadline,
        variant: z.enum(['farsight', 'control']).optional(),
        faelightId: z.string().max(64).optional(),
      })
    )
    .max(1000),
  jungleCamps: z
    .array(
      legacyJungleCamp.extend({
        knownRespawnTicks: z.strictObject({ blue: tick.nullable(), red: tick.nullable() }),
      })
    )
    .max(RIFT_CAMPS.length),
  scuttlers: z
    .strictObject({
      initialDeaths: z.number().int().min(0).max(2),
      unitIds: z.strictObject({ dragon: id.nullable(), baron: id.nullable() }),
      pending: z
        .strictObject({
          side: z.enum(['dragon', 'baron', 'both']),
          readyTick: tick,
          deathTick: tick.nullable(),
        })
        .nullable(),
      streakSide: z.enum(['dragon', 'baron']).nullable(),
      streakCount: tick,
      shrines: z
        .array(
          z.strictObject({
            river: z.enum(['dragon', 'baron']),
            team,
            startTick: tick,
            endTick: tick,
          })
        )
        .max(2),
      speedBuffs: z.array(z.strictObject({ unitId: id, team, endTick: tick })).max(100),
    })
    .nullable(),
  matchMode: z.enum(['practice', 'lanes']),
  teamPlans: z.strictObject({ blue: teamPlan, red: teamPlan }).nullable(),
  ruleset: z.literal(SNAPSHOT_RULESET),
  battlefield: z.enum(['rift', 'practice-fixture']),
  winner: team.nullable(),
  firstBloodClaimed: z.boolean(),
  tick,
  nextId: id,
  units: strictArray(1, 10000, isUnitVal),
  player,
  otherChampions: z.array(player).max(10000),
  projectiles: z.array(projectile).max(10000),
  singularities: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        x: z.number(),
        y: z.number(),
        origin: point,
        previous: point,
        point,
        launchTick: tick,
        arrivalTick: tick.nullable(),
        endTick: tick.nullable(),
        detonatedTick: tick.nullable(),
        detonateRequested: z.boolean(),
        damage: nonnegative,
        slowMultiplier: z.number().min(0).max(1),
        hits: z
          .array(
            z.strictObject({
              targetId: id,
              targetTeam: faction,
              targetRadius: nonnegative,
              contact: point,
              audience: uniqueAudience,
              detachedTick: tick.nullable(),
              frames: z
                .array(z.strictObject({ tick, x: z.number(), y: z.number() }))
                .min(1)
                .max(LUX_E_HIT_HISTORY_TICKS),
            })
          )
          .max(10000),
      })
    )
    .max(10000),
  ahriCharmAudio: z
    .array(
      z.strictObject({
        sourceId: id,
        team,
        castTick: tick,
        origin: point,
        castAudience: z.array(team).max(2),
        cancelTick: tick.nullable(),
        launch: z
          .strictObject({ tick, id, point, currentPoint: point, audience: z.array(team).max(2) })
          .nullable(),
        stop: z
          .strictObject({ tick, point, reason: z.enum(['hit', 'range', 'match-end']) })
          .nullable(),
        hit: z
          .strictObject({ tick, point, targetId: id, audience: z.array(team).max(2) })
          .nullable(),
      })
    )
    .max(1000),
  luxEAudio: z.strictObject({
    counts: z.strictObject({ cast: tick, flight: tick, zone: tick, hit: tick }),
    records: z
      .array(
        z.strictObject({
          sourceId: id,
          team,
          startTick: tick,
          point,
          aim: point,
          castOrdinal: tick,
          launch: z.strictObject({ tick, origin: point, zoneId: id, ordinal: tick }).nullable(),
          arrival: z.strictObject({ tick, ordinal: tick }).nullable(),
          hit: z.strictObject({ tick, ordinal: tick }).nullable(),
          stopTick: tick.nullable(),
          flightStopPoint: point.nullable(),
        })
      )
      .max(10000),
  }),
  nextBindingAudioVariant: z.union([z.literal(0), z.literal(1)]),
  bindingStops: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        origin: point,
        point,
        launchTick: tick,
        stopTick: tick,
        reason: z.enum(['hit-limit', 'range']),
        variant: z.union([z.literal(0), z.literal(1)]),
      })
    )
    .max(10000),
  nextSunlightVisual: id,
  ahriCounters: z
    .array(
      z.strictObject({
        sourceId: id,
        stacks: z.number().int().min(0).max(8),
        lastKillTick: tick.nullable(),
      })
    )
    .max(10000),
  ahriEssences: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        victimId: id,
        kind: z.enum(['minion', 'champion']),
        startTick: tick,
        lastTick: tick,
        level: z.number().int().min(1).max(18),
        power: nonnegative,
        heal: z.number().positive(),
        origin: point,
        position: point,
        previous: point,
        stopTick: tick.nullable(),
        stopReason: z.enum(['consumed', 'death', 'expired']).nullable(),
        healed: nonnegative.nullable(),
      })
    )
    .max(10000),
  ahriRushes: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        endTick: tick,
        nextCastTick: tick,
        remainingCasts: z.number().int().min(0).max(3),
        stopTick: tick.nullable(),
        stopReason: z.enum(['expired', 'death']).nullable(),
        resets: z
          .array(
            z.strictObject({
              essenceId: id,
              victimId: id,
              spawnTick: tick,
              consumeTick: tick,
              previousEndTick: tick,
              endTick: tick,
              previousRemaining: z.number().int().min(0).max(3),
              remaining: z.number().int().min(0).max(3),
            })
          )
          .max(10000),
        bursts: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(9999),
              rank: z.number().int().min(1).max(3),
              startTick: tick,
              damage: nonnegative,
              origin: point,
              destination: point,
              lastTick: tick,
              stopTick: tick.nullable(),
              stopReason: z.enum(['arrived', 'control', 'death', 'flash']).nullable(),
              stopPoint: point.nullable(),
              control: z
                .strictObject({ rootUntil: deadline, stunUntil: deadline, charmUntil: deadline })
                .nullable(),
              bolts: z
                .array(
                  z.strictObject({
                    index: z.number().int().min(0).max(2),
                    targetId: id,
                    position: point,
                    previous: point,
                    stopTick: tick.nullable(),
                    stopReason: z.enum(['hit', 'lost-target', 'expired']).nullable(),
                  })
                )
                .max(3),
            })
          )
          .min(1)
          .max(10000),
      })
    )
    .max(10000),
  ahriFoxFires: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        rank: z.number().int().min(1).max(5),
        damage: nonnegative,
        startTick: tick,
        releaseTick: tick,
        lastTick: tick,
        facing: z.number(),
        released: z.boolean(),
        stopTick: tick.nullable(),
        fires: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(2),
              phase: z.enum(['orbit', 'flight', 'spent']),
              position: point,
              previous: point,
              targetId: id.nullable(),
              dispatchTick: tick.nullable(),
              stopTick: tick.nullable(),
              stopReason: z.enum(['hit', 'lost-target', 'expired', 'death']).nullable(),
              hit: z.strictObject({ repeat: z.boolean(), minionBonus: z.boolean() }).nullable(),
            })
          )
          .length(3),
      })
    )
    .max(10000),
  ahriRVisuals: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        initialWindowEndTick: tick,
        initialRemainingCasts: z.number().int().min(0).max(3),
        windowEndTick: tick,
        remainingCasts: z.number().int().min(0).max(3),
        birthPose: eVisualPose,
        end: z
          .strictObject({
            ...rVisualAnchor.shape,
            reason: z.enum(['expired', 'death', 'match-end']),
            pose: eVisualPose,
          })
          .nullable(),
        sourceFrames: z
          .array(eVisualPose)
          .min(1)
          .max(AHRI_R_LAYOUT_SOURCE_POSE_TICKS + 1),
        sourceEnd: rVisualActorEnd.nullable(),
        changes: z
          .array(
            z.strictObject({
              tick,
              kind: z.enum(['cast', 'essence']),
              remainingCasts: z.number().int().min(0).max(3),
              windowEndTick: tick,
              burstIndex: z.number().int().min(0).max(9999).nullable(),
              reset: rVisualReset.nullable(),
              pose: eVisualPose,
            })
          )
          .min(1)
          .max(20000),
        bursts: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(9999),
              rank: z.number().int().min(1).max(3),
              startTick: tick,
              origin: point,
              destination: point,
              sourcePose: eVisualPose,
              dashFrames: z
                .array(rVisualFrame)
                .min(1)
                .max(Math.ceil((AHRI_R.dashDistance / AHRI_R.baseDashSpeed) * TICK_RATE)),
              dashEnd: z
                .strictObject({
                  ...rVisualAnchor.shape,
                  reason: z.enum(['arrived', 'control', 'death', 'flash', 'match-end']),
                  control: z
                    .strictObject({
                      rootUntil: deadline,
                      stunUntil: deadline,
                      charmUntil: deadline,
                    })
                    .nullable(),
                })
                .nullable(),
              bolts: z
                .array(
                  z.strictObject({
                    index: z.number().int().min(0).max(2),
                    targetId: id,
                    birth: rVisualAnchor,
                    frames: z.array(rVisualFrame).max(241),
                    end: z
                      .strictObject({
                        ...rVisualAnchor.shape,
                        reason: z.enum(['hit', 'lost-target', 'expired', 'match-end']),
                      })
                      .nullable(),
                    hit: z
                      .strictObject({
                        targetTeam: faction,
                        targetRig: z
                          .enum(Object.keys(MOBILE_CLIP_DURATIONS) as [MobileRig, ...MobileRig[]])
                          .nullable(),
                        pose: eVisualPose,
                      })
                      .nullable(),
                    targetFrames: z.array(eVisualPose).max(AHRI_R_VISUAL_POSE_TICKS + 1),
                    targetEnd: rVisualActorEnd.nullable(),
                  })
                )
                .max(3),
            })
          )
          .max(10000),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriEVisuals: z
    .array(
      z.strictObject({
        sourceId: id,
        team,
        rank: z.number().int().min(1).max(5),
        castTick: tick,
        releaseTick: tick,
        origin: point,
        aim: point,
        facing: z.number(),
        sourceRadius: z.number().positive(),
        castAudience: z.array(team).max(2),
        cancel: z
          .strictObject({
            tick,
            reason: z.enum(['death', 'match-end', 'no-launch', 'source-removed']),
          })
          .nullable(),
        launch: z
          .strictObject({
            tick,
            projectileId: id,
            point,
            direction: point,
            speed: z.number().positive(),
            radius: z.number().positive(),
            range: z.number().positive(),
            audience: z.array(team).max(2),
          })
          .nullable(),
        stop: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['hit', 'range', 'match-end', 'removed']),
            audience: z.array(team).max(2),
          })
          .nullable(),
        hit: z
          .strictObject({
            tick,
            targetId: id,
            targetTeam: z.enum(['blue', 'red', 'neutral']),
            point,
            targetPoint: point,
            targetFacing: z.number(),
            targetRadius: z.number().positive(),
            targetRig: z
              .enum(Object.keys(MOBILE_CLIP_DURATIONS) as [MobileRig, ...MobileRig[]])
              .nullable(),
            audience: z.array(team).max(2),
            targetAudience: z.array(team).max(2),
          })
          .nullable(),
        buff: z
          .strictObject({
            targetId: id,
            targetTeam: z.enum(['blue', 'red', 'neutral']),
            control: z.strictObject({
              sourceId: id,
              rank: z.number().int().min(1).max(5),
              startTick: tick,
              endTick: tick,
              tenacityApplied: z.boolean(),
            }),
            audience: z.array(team).max(2),
            stop: z
              .strictObject({
                tick,
                reason: z.enum([
                  'expired',
                  'death',
                  'replaced',
                  'match-end',
                  'control-ended',
                  'removed',
                ]),
              })
              .nullable(),
          })
          .nullable(),
        sourceFrames: z.array(eVisualPose).min(1).max(512),
        flightFrames: z
          .array(z.strictObject({ tick, previous: point, point, audience: z.array(team).max(2) }))
          .max(40),
        targetFrames: z.array(eVisualPose).max(512),
        targetEnd: z
          .strictObject({ tick, reason: z.enum(['death', 'removed']), pose: eVisualPose })
          .nullable(),
      })
    )
    .min(1)
    .max(1000)
    .optional(),
  ahriWVisuals: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        releaseTick: tick,
        facing: z.number(),
        origin: point,
        fires: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(2),
              birth: z.strictObject({ tick, point, audience: z.array(team).max(2) }),
              dispatch: z
                .strictObject({
                  tick,
                  point,
                  audience: z.array(team).max(2),
                  targetId: id,
                  sourcePoint: point,
                })
                .nullable(),
              end: z
                .strictObject({
                  tick,
                  point,
                  audience: z.array(team).max(2),
                  reason: z.enum(['hit', 'lost-target', 'expired', 'death', 'match-end']),
                })
                .nullable(),
              frames: z
                .array(
                  z.strictObject({
                    tick,
                    point,
                    audience: z.array(team).max(2),
                    phase: z.enum(['orbit', 'flight']),
                    sourcePoint: point,
                    targetPoint: point.nullable(),
                  })
                )
                .max(390),
            })
          )
          .length(3),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriQProjectileVisuals: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        launchTick: tick,
        origin: point,
        direction: point,
        birthAudience: audienceMax2,
        frames: strictArray(0, 480, isAhriQProjFrame),
        turn: z.strictObject({ tick, point, audience: audienceMax2 }).nullable(),
        end: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['caught', 'expired', 'lost-source', 'match-end']),
          })
          .nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriQCastVisuals: z
    .array(
      z.strictObject({
        sourceId: id,
        team,
        castTick: tick,
        origin: point,
        aim: point,
        birth: z.strictObject({ tick, audience: z.array(team).max(2) }).nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriRecallAudio: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        completeTick: tick,
        origin: point,
        audience: z.array(team).max(2),
        end: z
          .strictObject({ tick, point, reason: z.enum(['complete', 'cancelled', 'match-end']) })
          .nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriLifecycleAudio: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        levelAtDeath: z.number().int().min(1).max(18),
        respawnTick: tick,
        origin: point,
        audience: z.array(team).max(2),
        respawn: z.strictObject({ tick, point, audience: z.array(team).max(2) }).nullable(),
        terminalTick: tick.nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriAttackAudio: z
    .array(
      z.strictObject({
        sourceId: id,
        targetId: id,
        team,
        startTick: tick,
        releaseTick: tick,
        critical: z.boolean(),
        origin: point,
        audience: z.array(team).max(2),
        cancel: z
          .strictObject({ tick, reason: z.enum(['cancelled', 'death', 'match-end']) })
          .nullable(),
        launch: z
          .strictObject({
            id,
            tick,
            origin: point,
            currentPoint: point,
            audience: z.array(team).max(2),
            end: z
              .strictObject({
                tick,
                point,
                reason: z.enum(['hit', 'lost-target', 'range', 'match-end']),
                audience: z.array(team).max(2),
              })
              .nullable(),
          })
          .nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriPassiveAudio: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        victimId: id,
        kind: z.enum(['minion', 'champion']),
        startTick: tick,
        origin: point,
        currentPoint: point,
        audience: z.array(team).max(2),
        end: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['consumed', 'death', 'expired', 'match-end']),
            audience: z.array(team).max(2),
          })
          .nullable(),
      })
    )
    .min(1)
    .max(10000)
    .optional(),
  ahriSpiritRushAudio: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        windowEndTick: tick,
        origin: point,
        audience: z.array(team).max(2),
        end: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['expired', 'death', 'match-end']),
            audience: z.array(team).max(2),
          })
          .nullable(),
        bursts: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(9999),
              tick,
              origin: point,
              audience: z.array(team).max(2),
              dashEndTick: tick.nullable(),
              bolts: z
                .array(
                  z.strictObject({
                    index: z.number().int().min(0).max(2),
                    targetId: id,
                    currentPoint: point,
                    end: z
                      .strictObject({
                        tick,
                        point,
                        reason: z.enum(['hit', 'lost-target', 'expired', 'match-end']),
                        audience: z.array(team).max(2),
                      })
                      .nullable(),
                  })
                )
                .max(3),
            })
          )
          .min(1)
          .max(10000),
      })
    )
    .min(1)
    .max(1000)
    .optional(),
  ahriFoxFireAudio: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        startTick: tick,
        facing: z.number(),
        origin: point,
        audience: z.array(team).max(2),
        activationStop: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['released', 'expired', 'death', 'match-end']),
            audience: z.array(team).max(2),
          })
          .nullable(),
        fires: z
          .array(
            z.strictObject({
              index: z.number().int().min(0).max(2),
              launch: z
                .strictObject({
                  tick,
                  targetId: id,
                  sourcePoint: point,
                  origin: point,
                  currentPoint: point,
                  audience: z.array(team).max(2),
                })
                .nullable(),
              end: z
                .strictObject({
                  tick,
                  point,
                  reason: z.enum(['hit', 'lost-target', 'expired', 'death', 'match-end']),
                  audience: z.array(team).max(2),
                })
                .nullable(),
            })
          )
          .length(3),
      })
    )
    .min(1)
    .max(1000)
    .optional(),
  ahriOrbAudio: z
    .array(
      z.strictObject({
        sourceId: id,
        team,
        castTick: tick,
        origin: point,
        aim: point,
        castAudience: z.array(team).max(2),
        cancelTick: tick.nullable(),
        launch: z
          .strictObject({
            id,
            tick,
            origin: point,
            direction: point,
            currentPoint: point,
            audience: z.array(team).max(2),
          })
          .nullable(),
        turn: z
          .strictObject({ tick, point, currentPoint: point, audience: z.array(team).max(2) })
          .nullable(),
        end: z
          .strictObject({
            tick,
            point,
            reason: z.enum(['caught', 'expired', 'lost-source', 'match-end']),
            audience: z.array(team).max(2),
          })
          .nullable(),
        hits: z
          .array(
            z.strictObject({
              tick,
              point,
              targetId: id,
              leg: z.enum(['outward', 'return']),
              audience: z.array(team).max(2),
            })
          )
          .max(20000),
      })
    )
    .min(1)
    .max(1000)
    .optional(),
  ahriOrbs: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        team,
        rank: z.number().int().min(1).max(5),
        damage: nonnegative,
        origin: point,
        direction: point,
        position: point,
        previous: point,
        launchTick: tick,
        lastTick: tick,
        outwardHits: z.array(id).max(10000),
        returnHits: z.array(id).max(10000),
      })
    )
    .max(10000),
  sunlightVisuals: z
    .array(
      luxTargetVisual(SUNLIGHT_VISUAL_HISTORY_TICKS).extend({
        radius: z.number().positive(),
        audience: uniqueAudience,
        frames: strictArray(1, SUNLIGHT_VISUAL_HISTORY_TICKS, isDaybreakFrame),
      })
    )
    .max(10000),
  luxImpactVisuals: z.array(luxTargetVisual(LUX_IMPACT_HISTORY_TICKS)).max(10000),
  luxIlluminationVisuals: z
    .array(
      luxTargetVisual(LUX_ILLUMINATION_HISTORY_TICKS).extend({
        audience: z
          .array(team)
          .min(1)
          .max(2)
          .refine((v) => v.length < 2 || v[0] !== v[1]),
      })
    )
    .max(10000),
  luxAttackVisuals: z
    .array(
      z.strictObject({
        origin: point,
        id,
        sourceId: id,
        team,
        launchTick: tick,
        stopTick: tick.nullable(),
        frames: strictArray(1, LUX_ATTACK_PATH_FRAMES, isLuxAttackFrame),
      })
    )
    .max(10000),
  grompAttackVisuals: z
    .array(
      z.strictObject({
        origin: point,
        id,
        sourceId: id,
        team: z.literal('neutral'),
        launchTick: tick,
        stopTick: tick.nullable(),
        frames: z
          .array(z.strictObject({ tick, x: z.number(), y: z.number(), facing: z.number() }))
          .min(1)
          .max(GROMP_ATTACK_PATH_FRAMES),
      })
    )
    .max(10000),
  baronAttackVisuals: z
    .array(
      z.strictObject({
        id,
        sourceId: id,
        targetId: id,
        team: z.literal('neutral'),
        origin: point,
        initialTargetPoint: point,
        launchTick: tick,
        launchPose: savedPoseFrame,
        stopTick: tick.nullable(),
        stopReason: z.enum(['hit', 'target-lost', 'range', 'match-end']).nullable(),
        frames: z
          .array(
            z.strictObject({
              tick,
              x: z.number(),
              y: z.number(),
              facing: z.number(),
              distance: nonnegative.max(4000 + 1e-5),
              audience: baronAudience,
            })
          )
          .min(1)
          .max(BARON_ATTACK_PATH_FRAMES),
        impact: baronContact.nullable(),
      })
    )
    .max(10000),
  luxBeams: z
    .array(z.strictObject({ id, sourceId: id, team, origin: point, point, startTick: tick }))
    .max(10000),
  pendingAttackProjectiles: z.array(projectile).max(10000),
  randomState: z.number().int().min(0).max(0xffffffff),
  wave: tick,
  nextWaveTick: deadline,
  pendingSpawns: strictArray(0, 10000, isPendingSpawn),
  reveal: z.strictObject({ point, endTick: deadline }).nullable(),
  visionAreas: z
    .array(
      z.strictObject({
        kind: z.enum(['attack', 'scout']),
        sourceId: id.optional(),
        flight: z
          .strictObject({
            id,
            origin: point,
            direction: point,
            speed: z.number().positive(),
            launchTick: tick,
            arrivalTick: tick,
            distance: nonnegative,
          })
          .refine((f) => f.arrivalTick >= f.launchTick, 'Scout arrival precedes launch')
          .optional(),
        x: z.number(),
        y: z.number(),
        radius: nonnegative,
        unobstructed: z.boolean().optional(),
        team: faction,
        endTick: deadline,
      })
    )
    .max(10000),
  scoutVisuals: z
    .array(
      z.strictObject({
        x: z.number(),
        y: z.number(),
        team,
        flight: z.strictObject({
          id,
          origin: point,
          direction: point,
          speed: z.number().positive(),
          launchTick: tick,
          arrivalTick: tick,
          distance: nonnegative,
        }),
        stopTick: tick,
        endTick: tick,
      })
    )
    .max(10000),
  volleyHits: z.record(z.string().regex(/^\d+$/), z.array(id).max(10000)),
  commands: z.array(command).max(10000),
});
const legacySnapshot = snapshot.extend({
  jungleCamps: z
    .array(
      legacyJungleCamp
        .extend({
          // A legacy checkpoint cannot supply observations, even if it includes the empty field.
          knownRespawnTicks: z.strictObject({ blue: z.null(), red: z.null() }).optional(),
        })
        .transform((camp) => ({ ...camp, knownRespawnTicks: { blue: null, red: null } }))
    )
    .max(RIFT_CAMPS.length),
});
const RIFT_CAMP_BY_ID = new Map(RIFT_CAMPS.map((c) => [c.id, c]));
export function decodeSnapshot(text: string, battlefield: Battlefield) {
  if (text.length > 16 * 1024 * 1024) throw new Error('Saved match is too large.');
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    throw new Error('Saved match could not be read.');
  }
  const legacy =
    parsed !== null &&
    typeof parsed === 'object' &&
    'version' in parsed &&
    parsed.version === 185 &&
    'ruleset' in parsed &&
    parsed.ruleset === MILESTONE6_RULESET;
  const compatibleCheckpoint =
    parsed !== null &&
    typeof parsed === 'object' &&
    'version' in parsed &&
    'ruleset' in parsed &&
    typeof parsed.ruleset === 'string' &&
    ((parsed.version === 186 && MILESTONE7_RULESETS.includes(parsed.ruleset)) ||
      (parsed.version === 187 && MILESTONE8_RULESETS.includes(parsed.ruleset)) ||
      (parsed.version === 188 && MILESTONE9_RULESETS.includes(parsed.ruleset)) ||
      (parsed.version === 189 && MILESTONE10_RULESETS.includes(parsed.ruleset)) ||
      (parsed.version === 190 && parsed.ruleset === MILESTONE11_RULESET) ||
      (parsed.version === 191 && parsed.ruleset === FLASH_FACING_RULESET));
  const witnessedCampCheckpoint =
    parsed !== null &&
    typeof parsed === 'object' &&
    'version' in parsed &&
    parsed.version === 192 &&
    'ruleset' in parsed &&
    parsed.ruleset === WITNESSED_CAMP_TIMERS_RULESET;
  const migrating = legacy || compatibleCheckpoint || witnessedCampCheckpoint;
  const result = migrating
    ? (witnessedCampCheckpoint ? snapshot : legacySnapshot).safeParse({
        ...(parsed as object),
        version: SNAPSHOT_VERSION,
        ruleset: SNAPSHOT_RULESET,
      })
    : snapshot.safeParse(parsed);
  if (!result.success)
    throw new Error('Saved match is invalid or belongs to a different game version.', {
      cause: result.error,
    });
  const state = result.data;
  const unitById = new Map<number, (typeof state.units)[number]>();
  for (let i = 0; i < state.units.length; i++) unitById.set(state.units[i].id, state.units[i]);
  if (migrating && state.riftObjectives) {
    // Keep groups already on the map and all earned stacks; cancel any queued second group.
    const grubs = state.riftObjectives.voidgrubs;
    grubs.nextReadyTick =
      grubs.spawnsCompleted === 0 && state.tick < EPIC_OBJECTIVE_TIMING.voidgrubDespawnTick
        ? Math.max(
            EPIC_OBJECTIVE_TIMING.voidgrubFirstReadyTick,
            state.tick + EPIC_OBJECTIVE_TIMING.topPitEmergenceTicks + 1
          )
        : null;
  }
  const wardOwners = [state.player, ...state.otherChampions];
  if (legacy && state.riftObjectives) {
    for (const record of state.ahriRecallAudio ?? []) {
      if (record.completeTick !== record.startTick + RECALL_DURATION_TICKS) continue;
      const empoweredEnd = record.startTick + MID_EMPOWERED_RECALL_TICKS;
      const owner = wardOwners.find((candidate) => candidate.id === record.sourceId);
      const observedEnd =
        record.end?.reason === 'complete'
          ? record.end.tick
          : record.end === null
            ? owner?.recallEnd
            : null;
      if (observedEnd === empoweredEnd) record.completeTick = empoweredEnd;
    }
  }
  for (const owner of wardOwners) {
    const s = owner.trinket;
    if (
      s.createdTick > state.tick ||
      s.cooldownTick >
        state.tick + Math.max(WARD_POLICY.cooldownTicks, ORACLE_POLICY.cooldownTicks) ||
      (s.charges === WARD_SOURCE.maxCharges) !== (s.rechargeEndTick === null) ||
      (s.rechargeStartTick === null) !== (s.rechargeEndTick === null) ||
      (s.rechargeDurationTicks === null) !== (s.rechargeEndTick === null) ||
      (s.rechargeEndTick === null && s.rechargeStartProgress !== 0) ||
      (s.rechargeStartTick !== null &&
        (s.rechargeStartTick < s.createdTick ||
          s.rechargeStartTick > state.tick ||
          s.rechargeEndTick! <= state.tick ||
          s.rechargeDurationTicks! < trinketScaling(s.kind, 18).rechargeTicks ||
          s.rechargeDurationTicks! > trinketScaling(s.kind, 1).rechargeTicks ||
          s.rechargeEndTick !==
            s.rechargeStartTick +
              Math.ceil((1 - s.rechargeStartProgress) * s.rechargeDurationTicks!))) ||
      (s.order &&
        (s.kind !== 'ward' ||
          Math.abs(s.order.x) > battlefield.half ||
          Math.abs(s.order.y) > battlefield.half))
    )
      throw new Error('Saved trinket has invalid charge or placement clocks.');
    const scan = s.scan;
    const live = s.visuals.filter((v) => v.stopTick === null);
    if (
      live.length !== (scan && state.winner === null ? 1 : 0) ||
      (live.length && live[0].startTick !== scan!.startTick)
    )
      throw new Error('Saved Oracle presentation has no matching active scan.');
    for (const [index, v] of s.visuals.entries()) {
      const stop = v.stopTick,
        child = stop === null ? null : oracleChildTick(v.startTick, stop);
      if (
        v.startTick < s.createdTick ||
        v.startTick > state.tick ||
        (index > 0 && s.visuals[index - 1].startTick >= v.startTick) ||
        [v.origin, ...(v.childAnchor ? [v.childAnchor.point] : [])].some(
          (p) => Math.abs(p.x) > battlefield.half || Math.abs(p.y) > battlefield.half
        ) ||
        (stop === null) !== (v.endReason === null) ||
        (stop === null &&
          (v.childAnchor !== null || state.tick >= v.startTick + ORACLE_POLICY.durationTicks)) ||
        (stop !== null &&
          (stop > state.tick ||
            stop <= v.startTick + ORACLE_PRESENTATION.parentFirstBirthTick ||
            stop > v.startTick + ORACLE_POLICY.durationTicks ||
            state.tick >= oraclePresentationEndTick(v.startTick, stop) ||
            (v.endReason === 'expired' && stop !== v.startTick + ORACLE_POLICY.durationTicks) ||
            (v.endReason === 'recast' &&
              (stop >= v.startTick + ORACLE_POLICY.durationTicks ||
                (!s.visuals.some((next) => next.startTick >= stop) &&
                  !(scan && scan.startTick >= stop)))) ||
            (v.endReason === 'match-end' && (state.winner === null || stop !== state.tick)) ||
            (v.childAnchor !== null) !== (child !== null && child <= state.tick)))
      )
        throw new Error('Saved Oracle presentation has invalid ordering, anchors or stop clocks.');
    }
    if (
      scan &&
      state.winner !== null &&
      state.tick > scan.startTick + ORACLE_PRESENTATION.parentFirstBirthTick &&
      !s.visuals.some(
        (v) =>
          v.startTick === scan.startTick && v.stopTick === state.tick && v.endReason === 'match-end'
      )
    )
      throw new Error('Saved terminal Oracle scan has no stopped presentation.');
    if (!scan) continue;
    const firstPulse = scan.pulseStartTick;
    const invalidPulsePhase =
      firstPulse === null
        ? scan.nextPulseTick !== state.tick ||
          scan.echoes.length !== 0 ||
          state.tick > scan.startTick + 1 ||
          (state.tick > scan.startTick && state.winner === null)
        : firstPulse < scan.startTick ||
          firstPulse > scan.startTick + 1 ||
          firstPulse > state.tick ||
          scan.nextPulseTick <= firstPulse ||
          (scan.nextPulseTick - firstPulse) % ORACLE_POLICY.echoTicks !== 0;
    if (
      scan.startTick < s.createdTick ||
      scan.startTick > state.tick ||
      scan.endTick !== scan.startTick + ORACLE_POLICY.durationTicks ||
      scan.endTick <= state.tick ||
      scan.radius < ORACLE_SOURCE.startingRadius ||
      scan.radius > ORACLE_SOURCE.endingRadius ||
      scan.nextPulseTick < state.tick ||
      scan.nextPulseTick > state.tick + ORACLE_POLICY.echoTicks ||
      invalidPulsePhase ||
      new Set(scan.echoes.map((e) => e.targetId)).size !== scan.echoes.length
    )
      throw new Error('Saved Oracle scan has invalid bounds or clocks.');
    const unit = unitById.get(owner.id)!;
    if (!unit || unit.kind !== 'champion')
      throw new Error('Saved Oracle scan has no champion owner.');
    for (const e of scan.echoes) {
      const target = unitById.get(e.targetId);
      if (
        !target ||
        target.kind !== 'champion' ||
        target.team === unit.team ||
        e.createdTick < scan.startTick ||
        e.createdTick > state.tick ||
        e.createdTick !== scan.nextPulseTick - ORACLE_POLICY.echoTicks ||
        (e.createdTick - firstPulse!) % ORACLE_POLICY.echoTicks !== 0 ||
        e.endTick !== e.createdTick + ORACLE_POLICY.echoTicks ||
        e.endTick <= state.tick ||
        distance(e.point, e.origin) > scan.radius + 1e-6 ||
        [e.point, e.origin].some(
          (p) => Math.abs(p.x) > battlefield.half || Math.abs(p.y) > battlefield.half
        )
      )
        throw new Error('Saved Oracle silhouette has invalid target, bounds or clocks.');
    }
  }
  const wardCounts = new Map<number, number>();
  for (const u of state.units) {
    if ((u.kind === 'ward') !== !!u.ward) throw new Error('Saved ward has invalid unit identity.');
    if (!u.ward) continue;
    const p = u.ward,
      owner = ((u) => (u?.kind === 'champion' ? u : undefined))(unitById.get(p.ownerId));
    if (
      !owner ||
      owner.team !== u.team ||
      p.createdTick > state.tick ||
      p.expireTick - p.createdTick < wardScaling(1).lifeTicks ||
      p.expireTick - p.createdTick > wardScaling(18).lifeTicks ||
      (u.hp > 0 && p.expireTick <= state.tick) ||
      p.revealUntil < p.createdTick ||
      p.revealUntil > state.tick + WARD_POLICY.revealTicks ||
      u.maxHp !== WARD_SOURCE.health ||
      !Number.isInteger(u.hp) ||
      u.hp > WARD_SOURCE.health ||
      u.speed !== 0 ||
      u.damage !== 0 ||
      u.ai ||
      u.champion ||
      u.monster ||
      u.respawnTick !== null ||
      u.order.type !== 'idle' ||
      u.path.length ||
      u.releaseTick !== null ||
      u.attackCycle !== null ||
      u.animationTimeline !== null ||
      u.runClock !== null ||
      u.idleClock !== null ||
      u.slowUntil !== 0 ||
      u.slows.length ||
      u.criticalSlow !== null ||
      u.stunUntil !== 0 ||
      u.rootUntil !== 0 ||
      u.silenceUntil !== 0 ||
      u.illumination.length ||
      u.sunlight !== null ||
      u.cinderBurn !== null ||
      u.garenEShreds.length ||
      u.radius !== WARD_SOURCE.radius ||
      u.shields.length ||
      u.scorchclawBurns.length
    )
      throw new Error('Saved ward has invalid ownership, health or lifetime.');
    if (u.hp > 0) wardCounts.set(p.ownerId, (wardCounts.get(p.ownerId) ?? 0) + 1);
  }
  if ([...wardCounts.values()].some((count) => count > WARD_SOURCE.maxPlaced))
    throw new Error('Saved owner exceeds the placed ward limit.');
  const pendingWardOwners = new Set<string>();
  for (const p of state.pendingWards) {
    const owner = ((u) => (u?.kind === 'champion' ? u : undefined))(unitById.get(p.ownerId));
    if (
      !owner ||
      owner.team !== p.team ||
      pendingWardOwners.has(`${p.ownerId}:${p.startTick}`) ||
      p.startTick > state.tick ||
      p.readyTick !== p.startTick + WARD_POLICY.placementTicks ||
      p.readyTick <= state.tick ||
      Math.abs(p.origin.x) > battlefield.half ||
      Math.abs(p.origin.y) > battlefield.half ||
      Math.hypot(p.origin.x - p.point.x, p.origin.y - p.point.y) > WARD_SOURCE.range + 1e-7 ||
      p.lifeTicks < wardScaling(1).lifeTicks ||
      p.lifeTicks > wardScaling(18).lifeTicks ||
      Math.abs(p.point.x) > battlefield.half ||
      Math.abs(p.point.y) > battlefield.half
    )
      throw new Error('Saved ward placement has invalid ownership or clocks.');
    pendingWardOwners.add(`${p.ownerId}:${p.startTick}`);
  }

  if (
    state.companions.some((p) => p.acquisition.kind === 'fixture') &&
    (state.battlefield !== 'practice-fixture' ||
      state.encounter !== 'gromp' ||
      state.matchMode !== 'practice')
  )
    throw new Error('Saved fixture companions require the controlled Gromp encounter.');
  if (new Set(state.companions.map((p) => p.ownerId)).size !== state.companions.length)
    throw new Error('Saved companions have duplicate owners.');
  for (const p of state.companions) {
    const u = unitById.get(p.ownerId),
      owner = [state.player, ...state.otherChampions].find((s) => s.id === p.ownerId),
      clips = COMPANION_SOURCE.profiles[p.kind].clips,
      interval =
        (companionStage(p.fed) > 0
          ? COMPANION_SOURCE.controllerValues.LongTreatTimer!
          : COMPANION_SOURCE.controllerValues.TreatTimer!) * TICK_RATE;
    if (
      !u ||
      u.kind !== 'champion' ||
      !owner ||
      !Object.values(owner.summoners).includes('smite') ||
      p.createdTick > state.tick ||
      Math.abs(p.x) > battlefield.half ||
      Math.abs(p.y) > battlefield.half ||
      p.pose.startTick < p.createdTick ||
      p.pose.startTick > state.tick ||
      (p.fed === 35) !== (p.passive !== null) ||
      (p.passive !== null && p.passive.kind !== p.kind) ||
      p.fed > 0 !== p.firstMonsterDone ||
      p.fed >= 15 !== (p.firstEvolvedTick !== null) ||
      (p.fed === 35) !== (p.fullGrownTick !== null) ||
      (p.firstEvolvedTick !== null &&
        (p.firstEvolvedTick < p.createdTick || p.firstEvolvedTick > state.tick)) ||
      (p.fullGrownTick !== null &&
        (p.fullGrownTick < p.firstEvolvedTick! || p.fullGrownTick > state.tick)) ||
      Math.abs(p.previous.x) > battlefield.half ||
      Math.abs(p.previous.y) > battlefield.half ||
      p.path.some((v) => Math.abs(v.x) > battlefield.half || Math.abs(v.y) > battlefield.half) ||
      (p.pose.action === 'spawn' && p.pose.startTick !== p.createdTick) ||
      (p.pose.action === 'transform' &&
        p.pose.startTick !== p.firstEvolvedTick &&
        p.pose.startTick !== p.fullGrownTick) ||
      (p.nextTreatTick !== null &&
        (p.nextTreatTick <
          (p.fed < 15
            ? p.createdTick + COMPANION_POLICY.initialTreatTick
            : p.firstEvolvedTick! + 5400) ||
          (p.nextTreatTick -
            (p.fed < 15
              ? p.createdTick + COMPANION_POLICY.initialTreatTick
              : p.firstEvolvedTick! + 5400)) %
            interval !==
            0)) ||
      (p.fed === 35
        ? p.nextTreatTick !== null
        : p.nextTreatTick === null ||
          p.nextTreatTick <= state.tick ||
          p.nextTreatTick >
            Math.max(p.createdTick + COMPANION_POLICY.initialTreatTick, state.tick + interval)) ||
      p.nextStrikeTick > state.tick + COMPANION_POLICY.strikeTicks ||
      p.nextPathTick > state.tick + COMPANION_POLICY.pathTicks ||
      p.activeUntil > state.tick + COMPANION_POLICY.activeTicks ||
      (p.releaseTick !== null &&
        (p.releaseTick <= state.tick ||
          p.releaseTick > state.tick + COMPANION_POLICY.windupTicks ||
          p.targetId === null)) ||
      (!['idle', 'run'].includes(p.pose.action) &&
        u.hp > 0 &&
        state.tick >=
          p.pose.startTick + Math.ceil(clips[p.pose.action].durationSeconds * TICK_RATE)) ||
      (p.targetId !== null && !state.units.some((u) => u.id === p.targetId && u.kind === 'monster'))
    )
      throw new Error('Saved companion contains invalid ownership, feeding or combat clocks.');
    if (owner.inventory.some(isDoranStarter))
      throw new Error('Saved companion conflicts with the starter item group.');
    if (p.acquisition.kind === 'purchase') {
      const count = owner.inventory.filter((item) => item === p.kind).length;
      if (
        p.fed < 35
          ? count !== 1 || p.acquisition.consumedTick !== null
          : count !== 0 || p.acquisition.consumedTick !== p.fullGrownTick
      )
        throw new Error('Saved companion item and consumption state disagree.');
    }
    const passive = p.passive;
    if (passive?.kind === 'gustwalker') {
      for (const t of [passive.lastBrushTick, passive.killTick])
        if (
          t !== null &&
          (t < p.fullGrownTick! ||
            t > state.tick ||
            t + COMPANION_PASSIVES.gustwalker.decayTicks <= state.tick)
        )
          throw new Error('Saved Gustwalker contains invalid speed clocks.');
    } else if (passive?.kind === 'scorchclaw') {
      if (
        passive.nextStackTick <= state.tick ||
        passive.nextStackTick > state.tick + COMPANION_PASSIVE_POLICY.emberIntervalTicks ||
        (passive.nextStackTick - p.fullGrownTick!) % COMPANION_PASSIVE_POLICY.emberIntervalTicks !==
          0
      )
        throw new Error('Saved Scorchclaw contains invalid Ember phase.');
    } else if (passive?.kind === 'mosstomper') {
      if (
        (passive.rechargeTick !== null &&
          (passive.rechargeTick < p.fullGrownTick! ||
            passive.rechargeTick > state.tick + COMPANION_PASSIVES.mosstomper.rechargeTicks ||
            (u.hp > 0 && passive.rechargeTick <= state.tick))) ||
        (passive.rechargeTick === null &&
          u.hp > 0 &&
          !u.shields.some((s) => s.companionGrantTick !== undefined))
      )
        throw new Error('Saved Mosstomper contains invalid shield recharge.');
    }
  }
  for (const owner of [state.player, ...state.otherChampions]) {
    const items = owner.inventory.filter((item) => item !== null && companionItemKind(item));
    const p = state.companions.find((p) => p.ownerId === owner.id);
    if (
      items.length > 1 ||
      (items.length === 1 &&
        (!p || p.acquisition.kind !== 'purchase' || p.kind !== items[0] || p.fed === 35))
    )
      throw new Error('Saved inventory contains an invalid jungle companion item.');
  }
  if (state.matchMode === 'lanes' && state.battlefield !== 'rift')
    throw new Error('Lane matches require Summoner’s Rift.');
  if (
    state.jungleCamps.length !== (state.battlefield === 'rift' ? RIFT_CAMPS.length : 0) ||
    new Set(state.jungleCamps.map((c) => c.id)).size !== state.jungleCamps.length
  )
    throw new Error('Saved match has invalid jungle camps.');
  const river = state.scuttlers;
  if ((state.battlefield === 'rift') !== (river !== null))
    throw new Error('Saved match has invalid river controller.');
  const riverIds = new Set<number>();
  if (river) {
    const live = RIVER_SIDES.filter((side) => river.unitIds[side] !== null),
      pending = river.pending;
    if (
      new Set(Object.values(river.unitIds).filter((id) => id !== null)).size !== live.length ||
      (pending &&
        (live.length !== 0 ||
          pending.readyTick - SCUTTLER_POLICY.leadupTicks <= state.tick ||
          (pending.side === 'both'
            ? river.initialDeaths !== 0 ||
              pending.readyTick !== SCUTTLER_POLICY.firstReadyTick ||
              pending.deathTick !== null
            : river.initialDeaths !== 2 ||
              pending.deathTick === null ||
              pending.deathTick < SCUTTLER_POLICY.firstReadyTick ||
              pending.deathTick > state.tick ||
              pending.readyTick !== pending.deathTick + SCUTTLER_POLICY.respawnTicks ||
              pending.readyTick > state.tick + SCUTTLER_POLICY.respawnTicks ||
              river.streakSide !== pending.side))) ||
      (!pending &&
        (river.initialDeaths < 2 ? live.length !== 2 - river.initialDeaths : live.length !== 1)) ||
      (river.initialDeaths === 0
        ? river.streakSide !== null || river.streakCount !== 0
        : river.streakSide === null || river.streakCount < 1)
    )
      throw new Error('Saved river lifecycle is inconsistent.');
    for (const side of live) {
      const id = river.unitIds[side]!,
        u = unitById.get(id),
        home = riverHome(side, battlefield);
      if (
        !u ||
        u.kind !== 'monster' ||
        u.monster.species !== 'scuttler' ||
        u.hp <= 0 ||
        u.monster.scuttle?.river !== side ||
        u.monster.home.x !== home.x ||
        u.monster.home.y !== home.y ||
        !riverContains(side, u) ||
        (river.initialDeaths < 2 &&
          u.monster.spawn &&
          u.monster.spawn.readyTick !== SCUTTLER_POLICY.firstReadyTick) ||
        (river.initialDeaths === 2 &&
          (river.streakSide !== side ||
            (u.monster.spawn &&
              u.monster.spawn.readyTick <
                SCUTTLER_POLICY.firstReadyTick + SCUTTLER_POLICY.respawnTicks)))
      )
        throw new Error('Saved river has an invalid live Scuttler.');
      riverIds.add(id);
    }
    if (
      new Set(river.shrines.map((s) => s.river)).size !== river.shrines.length ||
      river.shrines.some(
        (s) =>
          s.startTick < SCUTTLER_POLICY.firstReadyTick ||
          s.startTick > state.tick ||
          s.endTick !== s.startTick + SCUTTLER_POLICY.shrineTicks ||
          s.endTick <= state.tick
      )
    )
      throw new Error('Saved river has invalid shrines.');
    if (
      new Set(river.speedBuffs.map((s) => s.unitId)).size !== river.speedBuffs.length ||
      river.speedBuffs.some((s) => {
        const u = unitById.get(s.unitId);
        return (
          !u ||
          u.kind !== 'champion' ||
          u.hp <= 0 ||
          u.team !== s.team ||
          s.endTick <= state.tick ||
          s.endTick > state.tick + SCUTTLER_POLICY.shrineLingerTicks
        );
      })
    )
      throw new Error('Saved river has invalid speed buffs.');
  }
  for (const u of state.units) {
    if (u.kind !== 'monster') continue;
    const motion = u.monster.scuttle;
    if ((u.monster.species === 'scuttler') !== !!motion)
      throw new Error('Saved monster has invalid peaceful movement state.');
    if (!motion) continue;
    if (
      (u.hp > 0 && !riverIds.has(u.id)) ||
      u.releaseTick !== null ||
      u.attackCycle !== null ||
      u.attackTarget !== null ||
      u.order.type === 'attack' ||
      u.monster.phase === 'returning' ||
      motion.nextThinkTick >
        Math.max(state.tick + SCUTTLER_POLICY.thinkTicks, u.monster.spawn?.readyTick ?? 0) ||
      (motion.grazeUntil !== null &&
        (motion.grazeUntil <= state.tick ||
          motion.grazeUntil > state.tick + SCUTTLER_POLICY.grazeTicks)) ||
      (motion.lastDamageTick !== null && motion.lastDamageTick > state.tick) ||
      (motion.fleeUntil !== null &&
        (motion.fleeUntil <= state.tick ||
          motion.fleeUntil > state.tick + SCUTTLER_POLICY.fleeTicks ||
          motion.lastDamageTick === null)) ||
      (u.monster.phase === 'engaged') !== (motion.fleeUntil !== null)
    )
      throw new Error('Saved Scuttler has an invalid peaceful timeline.');
  }
  const ownedMonsters = new Set<number>();
  const campByMonsterId = new Map<number, (typeof state.jungleCamps)[number]>();
  const splitParents = new Set<number>();
  for (const camp of state.jungleCamps) {
    const definition = RIFT_CAMP_BY_ID.get(camp.id)!;
    const leadup = campLeadupTicks(definition);
    const observed = Object.values(camp.knownRespawnTicks).filter((value) => value !== null);
    if (observed.length) {
      const leader =
        camp.nextSpawnTick === null && camp.unitIds[0] !== null && camp.unitIds[0] !== undefined
          ? unitById.get(camp.unitIds[0])
          : undefined;
      const readyTick = camp.nextSpawnTick ?? leader?.monster?.spawn?.readyTick;
      if (
        readyTick === undefined ||
        readyTick < definition.firstReadyTick + definition.respawnTicks ||
        readyTick <= state.tick ||
        observed.some((value) => value !== readyTick)
      )
        throw new Error('Saved jungle camp has invalid observed respawn knowledge.');
    }
    if (
      camp.unitIds.length !== definition.members.length ||
      camp.cleanupTicks.length !== definition.members.length
    )
      throw new Error('Saved camp has invalid member slots.');
    if (
      camp.splitWaves.length > definition.splits.length ||
      new Set(camp.splitWaves.map((s) => s.parentSlot)).size !== camp.splitWaves.length
    )
      throw new Error('Saved camp has invalid split waves.');
    for (const wave of camp.splitWaves) {
      const split = definition.splits.find((s) => s.parentSlot === wave.parentSlot);
      const parent = unitById.get(wave.parentId);
      if (
        !split ||
        camp.unitIds[wave.parentSlot] !== null ||
        splitParents.has(wave.parentId) ||
        wave.parentId >= state.nextId ||
        wave.deathTick < definition.firstReadyTick ||
        wave.deathTick > state.tick ||
        wave.readyTick !== wave.deathTick + definition.splitDelayTicks ||
        Math.abs(wave.point.x) > battlefield.half ||
        Math.abs(wave.point.y) > battlefield.half ||
        (wave.status === 'pending' && wave.readyTick <= state.tick) ||
        (wave.status === 'spawned' && wave.readyTick > state.tick) ||
        (wave.targetId !== null &&
          !state.units.some((u) => u.id === wave.targetId && u.kind === 'champion')) ||
        (wave.status !== 'spawned' &&
          split.childSlots.some((slot) => camp.unitIds[slot] !== null)) ||
        (parent &&
          (parent.kind !== 'monster' ||
            parent.monster.species !== definition.members[wave.parentSlot].species ||
            parent.deadAt !== wave.deathTick ||
            parent.x !== wave.point.x ||
            parent.y !== wave.point.y ||
            parent.facing !== wave.facing))
      )
        throw new Error('Saved camp has an invalid split wave.');
      splitParents.add(wave.parentId);
    }
    const pending = camp.splitWaves.some((s) => s.status === 'pending');
    if (camp.unitIds.every((id) => id === null) && !pending) {
      if (
        camp.splitWaves.length !== 0 ||
        camp.cleanupTicks.some((t) => t !== null) ||
        camp.nextSpawnTick === null ||
        camp.nextSpawnTick - leadup <= state.tick ||
        (state.tick < definition.firstReadyTick
          ? camp.nextSpawnTick !== definition.firstReadyTick
          : camp.nextSpawnTick > state.tick + definition.respawnTicks)
      )
        throw new Error('Saved jungle camp has an invalid spawn deadline.');
      continue;
    }
    if (camp.nextSpawnTick !== null || state.tick < definition.firstReadyTick - leadup)
      throw new Error('Saved jungle camp has invalid active members.');
    for (const split of definition.splits) {
      const wave = camp.splitWaves.find((s) => s.parentSlot === split.parentSlot);
      if ((camp.unitIds[split.parentSlot] === null) !== !!wave)
        throw new Error('Saved camp lost a parent split wave.');
    }
    for (const [slot, id] of camp.unitIds.entries()) {
      const cleanup = camp.cleanupTicks[slot];
      const marked =
        id !== null && camp.unitIds[0] === null && definition.cleanupDelayTicks !== null;
      if (
        marked
          ? cleanup === null ||
            cleanup <= state.tick ||
            cleanup > state.tick + definition.cleanupDelayTicks!
          : cleanup !== null
      )
        throw new Error('Saved jungle camp has invalid marked cleanup.');
      if (id === null) continue;
      const unit = unitById.get(id),
        member = definition.members[slot];
      const split = definition.splits.find((s) => s.childSlots.includes(slot));
      const wave = split
        ? camp.splitWaves.find((s) => s.parentSlot === split.parentSlot)
        : undefined;
      if (split && (!wave || wave.status !== 'spawned' || unit?.monster?.spawn !== null))
        throw new Error('Saved camp has invalid split children.');
      const home = split
        ? splitMemberHomes(definition, wave!, battlefield)[split.childSlots.indexOf(slot)]
        : campMemberHome(definition, slot, battlefield);
      if (
        !unit ||
        unit.kind !== 'monster' ||
        unit.hp <= 0 ||
        ownedMonsters.has(id) ||
        unit.monster.species !== member.species ||
        unit.monster.home.x !== home.x ||
        unit.monster.home.y !== home.y ||
        (unit.monster.spawn && unit.monster.spawn.clip !== member.spawnClip) ||
        (state.tick < definition.firstReadyTick &&
          unit.monster.spawn?.readyTick !== definition.firstReadyTick)
      )
        throw new Error('Saved jungle camp has an invalid active monster.');
      ownedMonsters.add(id);
      campByMonsterId.set(id, camp);
    }
  }
  if (
    state.encounter &&
    (state.battlefield !== 'practice-fixture' || state.matchMode !== 'practice')
  )
    throw new Error('Controlled neutral encounters require the development practice fixture.');
  const barons = state.units.filter(
    (u): u is typeof u & { monster: NonNullable<typeof u.monster> } =>
      u.kind === 'monster' && u.monster?.species === 'baron'
  );
  const objective = state.riftBaron;
  const liveBaronEnabled =
    (battlefield.publicRift === true || battlefield.rosterPlaytestBaron === true) &&
    state.battlefield === 'rift' &&
    state.matchMode === 'lanes';
  if (liveBaronEnabled !== (objective !== null))
    throw new Error('Saved Rift Baron requires its trusted roster playtest match.');
  if (objective) {
    const readyTick = baronReadyTick(objective.lastClear?.tick ?? null);
    const startTick = readyTick - BARON.spawnClipTicks;
    const active = barons.find((u) => u.id === objective.unitId);
    if (
      (objective.lastClear &&
        (objective.lastClear.tick < RIFT_BARON.firstReadyTick ||
          objective.lastClear.tick > state.tick)) ||
      new Set(objective.holders).size !== objective.holders.length ||
      objective.holders.some((id) => {
        const clear = objective.lastClear;
        const holder = unitById.get(id);
        return (
          !clear?.team ||
          state.tick >= clear.tick + RIFT_BARON.handDurationTicks ||
          holder?.kind !== 'champion' ||
          holder.team !== clear.team ||
          holder.hp <= 0
        );
      }) ||
      barons.length > 1 ||
      (objective.unitId === null
        ? !state.winner && state.tick >= startTick
        : !active || active.hp <= 0 || state.tick < startTick) ||
      barons.some((baron) => {
        const { home, spawn } = baron.monster;
        return (
          home.x !== RIFT_BARON.point.x ||
          home.y !== RIFT_BARON.point.y ||
          baron.x !== home.x ||
          baron.y !== home.y ||
          baron.speed !== 0 ||
          (baron === active
            ? state.tick < readyTick
              ? spawn?.clip !== 'spawn' ||
                spawn.startTick !== startTick ||
                spawn.readyTick !== readyTick
              : spawn !== null
            : baron.hp !== 0 || !objective.lastClear || baron.deadAt !== objective.lastClear.tick)
        );
      })
    )
      throw new Error('Saved Rift Baron has an invalid spawn, unit or clear.');
  } else if (
    (state.encounter === 'baron' || barons.length > 0) &&
    (!battlefield.developmentBaron || state.encounter !== 'baron')
  )
    throw new Error('Saved Baron requires its trusted development encounter.');
  if (
    state.units.some(
      (u) =>
        u.monster?.species === 'baron' &&
        (u.rootUntil !== 0 ||
          u.stunUntil !== 0 ||
          u.silenceUntil !== 0 ||
          u.charm !== null ||
          u.slowUntil !== 0 ||
          u.criticalSlow !== null ||
          u.slows.length !== 0)
    )
  )
    throw new Error('Saved Baron cannot carry root, stun, silence, Charm or slows.');
  if (
    unitById.get(state.player.id)?.champion === 'garen' &&
    !(
      state.battlefield === 'practice-fixture' ||
      (state.battlefield === 'rift' &&
        (battlefield.publicRift === true ||
          (battlefield.developmentGaren && state.matchMode === 'lanes')))
    )
  )
    throw new Error('Garen player kit requires the development practice fixture or Rift trial.');
  for (const unit of state.units) {
    if (unit.charm) {
      const c = unit.charm,
        victimOwner = [state.player, ...state.otherChampions].find((o) => o.id === unit.id),
        courage = victimOwner?.garenW,
        garenTenacityApplied =
          !!courage && c.startTick >= courage.startTick && c.startTick < courage.upfrontUntil,
        hasExtraTenacity =
          !!victimOwner?.runeState ||
          !!victimOwner?.inventory.some((item) => item === 'mercs' || item === 'steraks') ||
          !!state.riftObjectives,
        source = unitById.get(c.sourceId),
        owner = [state.player, ...state.otherChampions].find((o) => o.id === c.sourceId);
      if (
        state.winner ||
        unit.hp <= 0 ||
        !source ||
        source.champion !== 'ahri' ||
        source.team === unit.team ||
        !owner ||
        owner.spellRanks.e < c.rank ||
        !validCharmDuration(c, hasExtraTenacity) ||
        (!hasExtraTenacity && c.tenacityApplied !== garenTenacityApplied) ||
        ['ward', 'turret', 'nexus', 'inhibitor'].includes(unit.kind) ||
        (unit.kind === 'monster' &&
          (unit.monster.phase === 'returning' ||
            (unit.monster.phase === 'spawning' &&
              !!unit.monster.spawn &&
              state.tick < unit.monster.spawn.readyTick))) ||
        !['idle', 'move'].includes(unit.order.type) ||
        c.startTick > state.tick ||
        c.endTick <= state.tick
      )
        throw new Error('Saved match contains invalid Charm control.');
    }
    if (
      unit.champion === 'masteryi' &&
      !(
        (state.battlefield === 'practice-fixture' &&
          (unit.id !== state.player.id ||
            (battlefield.developmentMasterYi && state.matchMode === 'practice'))) ||
        (state.battlefield === 'rift' &&
          (battlefield.publicRift === true ||
            (battlefield.developmentMasterYiRift && state.matchMode === 'lanes')))
      )
    )
      throw new Error('Master Yi requires a trusted development practice or Rift context.');
    if (
      unit.champion === 'ahri' &&
      !(
        (state.battlefield === 'practice-fixture' &&
          (unit.id !== state.player.id ||
            (battlefield.developmentAhri && state.matchMode === 'practice'))) ||
        (state.battlefield === 'rift' &&
          (battlefield.publicRift === true ||
            (battlefield.developmentAhriRift && state.matchMode === 'lanes')))
      )
    )
      throw new Error('Ahri requires a trusted development practice or Rift context.');
    if (
      unit.champion === 'leona' &&
      !(
        (state.battlefield === 'practice-fixture' &&
          (unit.id !== state.player.id || state.matchMode === 'practice')) ||
        (state.battlefield === 'rift' &&
          (battlefield.publicRift === true ||
            (battlefield.developmentLeona && state.matchMode === 'lanes')))
      )
    )
      throw new Error('Leona requires the development practice fixture or Rift lane trial.');
    if (unit.kind === 'monster') {
      const spawn = unit.monster.spawn;
      const profile = MONSTERS[unit.monster.species];
      const owner = campByMonsterId.get(unit.id);
      const leadup =
        unit.id === objective?.unitId
          ? BARON.spawnClipTicks
          : owner
            ? campLeadupTicks(RIFT_CAMP_BY_ID.get(owner.id)!)
            : profile.spawnLeadupTicks;
      if (
        (unit.monster.phase === 'spawning' && !spawn) ||
        (spawn &&
          (spawn.startTick > state.tick ||
            spawn.readyTick - spawn.startTick !== leadup ||
            state.tick >=
              spawn.startTick +
                monsterSpawnClipTicks(unit.monster.species, spawn.clip) +
                (unit.monster.species === 'scuttler' ? SCUTTLER_POLICY.hiddenTicks : 0) ||
            (unit.monster.phase === 'spawning') !== state.tick < spawn.readyTick ||
            unit.monster.phase === 'engaged' ||
            unit.monster.phase === 'returning' ||
            unit.hp !== unit.maxHp ||
            unit.deadAt !== null ||
            unit.x !== unit.monster.home.x ||
            unit.y !== unit.monster.home.y ||
            unit.releaseTick !== null ||
            unit.attackCycle !== null ||
            unit.runClock !== null ||
            unit.idleClock !== null))
      )
        throw new Error('Saved monster contains an invalid spawn sequence.');
    }
    if (unit.kind === 'monster' && unit.monster.targetId !== null) {
      const target = unitById.get(unit.monster.targetId);
      if (
        !target ||
        target.team === 'neutral' ||
        ['turret', 'inhibitor', 'nexus'].includes(target.kind)
      )
        throw new Error('Saved monster contains an invalid aggressor.');
    }
    const fixed = ['turret', 'inhibitor', 'nexus'].includes(unit.kind);
    const idle = unit.structureIdle;
    const knowledge = unit.structureKnowledge;
    if (
      !!knowledge !== fixed ||
      (knowledge &&
        idle &&
        (['blue', 'red'] as const).some((team) => {
          const knownDeath = knowledge[team];
          if (knownDeath !== null && knownDeath > state.tick) return true;
          if (unit.deadAt !== null) return knownDeath !== unit.deadAt;
          return (
            knownDeath !== null &&
            (knownDeath < idle.observedStartTicks[team] || knownDeath >= idle.startTick)
          );
        }))
    )
      throw new Error('Saved match contains invalid structure destruction knowledge.');
    if (
      !!idle !== fixed ||
      (idle &&
        (idle.startTick > state.tick ||
          Object.values(idle.observedStartTicks).some((start) => start > idle.startTick) ||
          (unit.deadAt !== null && idle.startTick > unit.deadAt)))
    )
      throw new Error('Saved match contains an invalid structure idle clock.');
    const timeline = unit.animationTimeline,
      durations = mobileClipDurations(unit);
    if (!validAnimationTimeline(timeline, durations, state.tick))
      throw new Error('Saved match contains an invalid animation timeline.');
    for (const clock of [unit.runClock, unit.idleClock])
      if (clock && (clock.startTick > state.tick || clock.previous > clock.current))
        throw new Error('Saved match contains an invalid animation clock.');
  }
  const sunlightIds = new Set<number>();
  for (const v of state.sunlightVisuals) {
    const source = unitById.get(v.sourceId),
      target = unitById.get(v.targetId),
      last = v.frames.at(-1)!;
    const durations =
      v.targetRig && Object.hasOwn(MOBILE_CLIP_DURATIONS, v.targetRig)
        ? MOBILE_CLIP_DURATIONS[v.targetRig as keyof typeof MOBILE_CLIP_DURATIONS]
        : undefined;
    if (
      sunlightIds.has(v.id) ||
      v.id >= state.nextSunlightVisual ||
      source?.champion !== 'leona' ||
      source.team !== v.team ||
      v.critical ||
      v.targetTransform !== null ||
      (v.targetRig !== null && !durations) ||
      v.targetId >= state.nextId ||
      (target &&
        (target.team === v.team ||
          isStructureKind(target.kind) ||
          target.kind === 'ward' ||
          impactTargetRig(target) !== v.targetRig ||
          target.radius !== v.radius)) ||
      v.startTick > state.tick ||
      state.tick >= v.startTick + SUNLIGHT_VISUAL_HISTORY_TICKS ||
      v.frames.length !== state.tick - v.startTick + 1 ||
      (v.detachedTick !== null && (v.detachedTick < v.startTick || v.detachedTick > state.tick)) ||
      (v.detachedTick === null &&
        (!target ||
          target.hp <= 0 ||
          last.x !== target.x ||
          last.y !== target.y ||
          last.facing !== target.facing ||
          !sameAnimationTimeline(last.animationTimeline, target.animationTimeline))) ||
      v.frames.some(
        (f, i) =>
          f.tick !== v.startTick + i ||
          f.structurePose !== null ||
          !validAnimationTimeline(f.animationTimeline, durations, f.tick) ||
          (f.animationTimeline !== null &&
            (v.detachedTick === null || f.tick < v.detachedTick) &&
            f.animationTimeline.tick !== f.tick) ||
          (i > 0 &&
            v.detachedTick !== null &&
            f.tick > v.detachedTick &&
            (f.x !== v.frames[i - 1].x ||
              f.y !== v.frames[i - 1].y ||
              f.facing !== v.frames[i - 1].facing ||
              !sameAnimationTimeline(f.animationTimeline, v.frames[i - 1].animationTimeline) ||
              JSON.stringify(f.audience) !== JSON.stringify(v.frames[i - 1].audience)))
      )
    )
      throw new Error('Saved match contains invalid Sunlight presentation.');
    sunlightIds.add(v.id);
  }
  const impactIds = new Set<number>();
  for (const [visual, trigger] of [
    ...state.luxImpactVisuals.map((v) => [v, false] as const),
    ...state.luxIlluminationVisuals.map((v) => [v, true] as const),
  ]) {
    const source = unitById.get(visual.sourceId);
    const target = unitById.get(visual.targetId);
    const flight = state.luxAttackVisuals.find((v) => v.id === visual.id);
    const last = visual.frames.at(-1)!;
    const structureProfile =
      visual.targetRig && Object.hasOwn(STRUCTURE_ANIMATION_PROFILES, visual.targetRig)
        ? STRUCTURE_ANIMATION_PROFILES[visual.targetRig as StructureRig]
        : undefined;
    const mobileDurations =
      visual.targetRig && Object.hasOwn(MOBILE_CLIP_DURATIONS, visual.targetRig)
        ? MOBILE_CLIP_DURATIONS[visual.targetRig as keyof typeof MOBILE_CLIP_DURATIONS]
        : undefined;
    if (
      (!structureProfile && visual.targetTransform !== null) ||
      (target &&
        JSON.stringify(visual.targetTransform) !==
          JSON.stringify(target.structureTransform ?? null)) ||
      impactIds.has(visual.id) ||
      visual.id >= state.nextId ||
      source?.champion !== 'lux' ||
      source.team !== visual.team ||
      (target && (target.team === visual.team || impactTargetRig(target) !== visual.targetRig)) ||
      visual.targetId >= state.nextId ||
      (!trigger &&
        (!flight || flight.sourceId !== visual.sourceId || flight.stopTick !== visual.startTick)) ||
      (trigger &&
        (visual.critical ||
          visual.targetTransform !== null ||
          !!structureProfile ||
          (target && isStructureKind(target.kind)))) ||
      visual.startTick > state.tick ||
      state.tick >=
        visual.startTick + (trigger ? LUX_ILLUMINATION_HISTORY_TICKS : LUX_IMPACT_HISTORY_TICKS) ||
      visual.frames.length !== state.tick - visual.startTick + 1 ||
      (visual.detachedTick !== null &&
        (visual.detachedTick < visual.startTick || visual.detachedTick > state.tick)) ||
      (visual.detachedTick === null &&
        (!target ||
          target.hp <= 0 ||
          last.x !== target.x ||
          last.y !== target.y ||
          last.facing !== target.facing ||
          !sameAnimationTimeline(last.animationTimeline, target.animationTimeline) ||
          (structureProfile &&
            !sameStructurePose(
              last.structurePose,
              structurePose(
                {
                  destroyed: false,
                  deathTick: null,
                  idleStartTick: target.structureIdle!.startTick,
                },
                structureAnimationProfile(target),
                state.tick,
                1
              )
            )))) ||
      visual.frames.some(
        (f, i) =>
          f.tick !== visual.startTick + i ||
          !!f.structurePose !== !!structureProfile ||
          (f.structurePose !== null &&
            structureProfile !== undefined &&
            (() => {
              const p = f.structurePose,
                duration =
                  structureProfile.durations[p.clip as keyof typeof structureProfile.durations];
              if (!Object.hasOwn(structureProfile.durations, p.clip) || p.time > duration)
                return true;
              if (
                (visual.detachedTick === null || f.tick < visual.detachedTick) &&
                p.kind !== 'idle'
              )
                return true;
              if (p.kind === 'idle') return p.clip !== 'idle1' || !p.loop;
              if (p.kind === 'dead-idle')
                return (
                  p.clip !== structureProfile.deadIdleClip ||
                  !p.loop ||
                  !structureProfile.animateDestruction
                );
              return (
                p.clip !== structureProfile.destroyedClip ||
                p.loop ||
                (!structureProfile.animateDestruction && p.time !== 0)
              );
            })()) ||
          !validAnimationTimeline(f.animationTimeline, mobileDurations, f.tick) ||
          (f.animationTimeline !== null &&
            (visual.detachedTick === null || f.tick < visual.detachedTick) &&
            f.animationTimeline.tick !== f.tick) ||
          (i > 0 &&
            visual.detachedTick !== null &&
            f.tick > visual.detachedTick &&
            (f.x !== visual.frames[i - 1].x ||
              f.y !== visual.frames[i - 1].y ||
              f.facing !== visual.frames[i - 1].facing ||
              !sameAnimationTimeline(f.animationTimeline, visual.frames[i - 1].animationTimeline) ||
              !sameStructurePose(f.structurePose, visual.frames[i - 1].structurePose)))
      )
    )
      throw new Error('Saved match contains an invalid Lux impact visual.');
    impactIds.add(visual.id);
  }
  const attackVisualIds = new Set<number>();
  for (const visual of state.luxAttackVisuals) {
    const source = unitById.get(visual.sourceId);
    const p = state.projectiles.find((p) => p.id === visual.id);
    const lastTick = visual.stopTick ?? state.tick;
    const firstTick = Math.max(visual.launchTick, lastTick - LUX_ATTACK_PATH_FRAMES + 1);
    if (
      attackVisualIds.has(visual.id) ||
      visual.id >= state.nextId ||
      [
        ...state.units,
        ...state.pendingAttackProjectiles,
        ...state.luxBeams,
        ...state.singularities,
      ].some((e) => e.id === visual.id) ||
      state.scoutVisuals.some((v) => v.flight.id === visual.id) ||
      source?.champion !== 'lux' ||
      source.team !== visual.team ||
      visual.launchTick > lastTick ||
      lastTick > state.tick ||
      (visual.stopTick !== null && state.tick >= visual.stopTick + LUX_ATTACK_VISUAL_TAIL_TICKS) ||
      visual.frames.length !== lastTick - firstTick + 1 ||
      visual.frames.some((f, i) => {
        if (f.tick !== firstTick + i) return true;
        const previous = visual.frames[i - 1];
        const relativeTick = f.tick - visual.launchTick;
        const stop = visual.stopTick === null ? Infinity : visual.stopTick - visual.launchTick;
        const count = luxEmissionCount(
          LUX_BASIC_TRAIL.rate,
          relativeTick,
          LUX_BASIC_TRAIL.emitterLife,
          stop
        );
        const priorCount = luxEmissionCount(
          LUX_BASIC_TRAIL.rate,
          relativeTick - 1,
          LUX_BASIC_TRAIL.emitterLife,
          stop
        );
        if (count <= 1) return f.trailDistance !== 0;
        if (!previous) return false; // The retired prefix owns the absolute distance.
        let expected = previous.trailDistance;
        if (count > priorCount) {
          const priorBirth =
            visual.launchTick + luxEmissionBirthTick(LUX_BASIC_TRAIL.rate, priorCount);
          const anchor = visual.frames.find((p) => p.tick === priorBirth);
          if (!anchor) return f.trailDistance < previous.trailDistance;
          expected += Math.hypot(f.x - anchor.x, f.y - anchor.y);
        }
        return (
          !Number.isFinite(expected) ||
          Math.abs(f.trailDistance - expected) > 1e-8 * Math.max(1, expected, f.trailDistance)
        );
      }) ||
      (visual.stopTick === null
        ? !p ||
          p.type !== 'attack' ||
          p.source !== visual.sourceId ||
          p.team !== visual.team ||
          p.launchTick !== visual.launchTick ||
          p.origin?.x !== visual.origin.x ||
          p.origin?.y !== visual.origin.y ||
          p.x !== visual.frames.at(-1)!.x ||
          p.y !== visual.frames.at(-1)!.y
        : !!p)
    )
      throw new Error('Saved match contains an invalid Lux attack visual.');
    attackVisualIds.add(visual.id);
  }
  for (const p of state.projectiles) {
    if (
      p.type === 'attack' &&
      unitById.get(p.source)?.champion === 'lux' &&
      !attackVisualIds.has(p.id)
    )
      throw new Error('Saved Lux attack lacks presentation history.');
  }
  const grompAttackIds = new Set<number>();
  for (const visual of state.grompAttackVisuals) {
    const source = unitById.get(visual.sourceId),
      p = state.projectiles.find((p) => p.id === visual.id),
      lastTick = visual.stopTick ?? state.tick,
      firstTick = Math.max(visual.launchTick, lastTick - GROMP_ATTACK_PATH_FRAMES + 1);
    if (
      grompAttackIds.has(visual.id) ||
      attackVisualIds.has(visual.id) ||
      visual.id >= state.nextId ||
      [
        ...state.units,
        ...state.pendingAttackProjectiles,
        ...state.luxBeams,
        ...state.singularities,
      ].some((e) => e.id === visual.id) ||
      state.scoutVisuals.some((v) => v.flight.id === visual.id) ||
      state.luxImpactVisuals.some((v) => v.id === visual.id) ||
      state.luxIlluminationVisuals.some((v) => v.id === visual.id) ||
      source?.kind !== 'monster' ||
      source.monster.species !== 'gromp' ||
      visual.launchTick > lastTick ||
      lastTick > state.tick ||
      (visual.stopTick !== null &&
        state.tick >= visual.stopTick + GROMP_ATTACK_VISUAL_TAIL_TICKS) ||
      visual.frames.length !== lastTick - firstTick + 1 ||
      visual.frames.some((f, i) => f.tick !== firstTick + i) ||
      (visual.stopTick === null
        ? !p ||
          p.type !== 'attack' ||
          p.team !== 'neutral' ||
          p.source !== visual.sourceId ||
          p.launchTick !== visual.launchTick ||
          p.origin?.x !== visual.origin.x ||
          p.origin?.y !== visual.origin.y ||
          p.x !== visual.frames.at(-1)!.x ||
          p.y !== visual.frames.at(-1)!.y ||
          Math.abs(visual.frames.at(-1)!.facing - Math.atan2(p.direction.x, p.direction.y)) > 1e-8
        : !!p)
    )
      throw new Error('Saved match contains an invalid Gromp attack visual.');
    grompAttackIds.add(visual.id);
  }
  const baronAttackIds = new Set<number>();
  for (const visual of state.baronAttackVisuals) {
    const source = unitById.get(visual.sourceId),
      target = unitById.get(visual.targetId),
      projectile = state.projectiles.find((p) => p.id === visual.id),
      last = visual.frames.at(-1)!,
      firstTick = visual.launchTick,
      stop = visual.stopTick,
      impact = visual.impact,
      expiry =
        stop === null
          ? Infinity
          : Math.max(
              visual.launchTick + BARON_BASIC_CAST_TICKS,
              stop + BARON_ATTACK_FLIGHT_TAIL_TICKS,
              impact ? impact.startTick + BARON_ATTACK_HIT_HISTORY_TICKS : 0
            );
    const eligible =
      !target ||
      (target.team !== 'neutral' &&
        !['turret', 'inhibitor', 'nexus', 'ward', 'monster'].includes(target.kind));
    if (
      baronAttackIds.has(visual.id) ||
      visual.id >= state.nextId ||
      visual.targetId >= state.nextId ||
      source?.kind !== 'monster' ||
      source.monster.species !== 'baron' ||
      !eligible ||
      state.luxAttackVisuals.some((v) => v.id === visual.id) ||
      state.grompAttackVisuals.some((v) => v.id === visual.id) ||
      state.luxImpactVisuals.some((v) => v.id === visual.id) ||
      state.scoutVisuals.some((v) => v.flight.id === visual.id) ||
      Math.hypot(
        visual.initialTargetPoint.x - visual.origin.x,
        visual.initialTargetPoint.y - visual.origin.y
      ) > 4000 ||
      visual.launchPose.tick !== visual.launchTick ||
      visual.launchPose.x !== visual.origin.x ||
      visual.launchPose.y !== visual.origin.y ||
      visual.launchPose.animationTimeline?.primary.kind !== 'attack' ||
      !validPoseFrame(visual.launchPose, 'sru-baron-base', true) ||
      visual.launchTick > state.tick ||
      (stop !== null && (stop < visual.launchTick || stop > state.tick)) ||
      (stop ?? state.tick) - visual.launchTick >
        Math.ceil((4000 / MONSTERS.baron.missileSpeed) * TICK_RATE) ||
      state.tick >= expiry ||
      (stop === null
        ? visual.stopReason !== null || impact !== null
        : visual.stopReason === null) ||
      (visual.stopReason === 'hit') !== (impact !== null) ||
      (visual.stopReason === 'match-end' && state.winner === null) ||
      (visual.stopReason === 'range' && Math.abs(last.distance - 4000) > 1e-6) ||
      visual.frames.length !== state.tick - firstTick + 1 ||
      visual.frames.some((frame, index) => {
        if (frame.tick !== firstTick + index) return true;
        const previous = visual.frames[index - 1];
        const base =
          previous ?? (frame.tick === visual.launchTick ? { ...visual.origin, distance: 0 } : null);
        if (
          frame.distance + 1e-7 <
          Math.hypot(frame.x - visual.origin.x, frame.y - visual.origin.y)
        )
          return true;
        if (!base) return false;
        const travel = Math.hypot(frame.x - base.x, frame.y - base.y);
        return (
          Math.abs(frame.distance - base.distance - travel) > 1e-7 ||
          travel > MONSTERS.baron.missileSpeed / TICK_RATE + 1e-7 ||
          (travel > 1e-7 &&
            Math.abs(
              Math.atan2(
                Math.sin(frame.facing - Math.atan2(frame.x - base.x, frame.y - base.y)),
                Math.cos(frame.facing - Math.atan2(frame.x - base.x, frame.y - base.y))
              )
            ) > 1e-7) ||
          (previous &&
            stop !== null &&
            frame.tick > stop &&
            (frame.x !== previous.x ||
              frame.y !== previous.y ||
              frame.facing !== previous.facing ||
              frame.distance !== previous.distance))
        );
      }) ||
      (stop === null
        ? !projectile ||
          projectile.type !== 'attack' ||
          projectile.team !== 'neutral' ||
          projectile.source !== visual.sourceId ||
          projectile.target !== visual.targetId ||
          projectile.launchTick !== visual.launchTick ||
          projectile.origin?.x !== visual.origin.x ||
          projectile.origin?.y !== visual.origin.y ||
          projectile.x !== last.x ||
          projectile.y !== last.y ||
          Math.abs(last.facing - Math.atan2(projectile.direction.x, projectile.direction.y)) >
            1e-8 ||
          Math.abs(last.distance - (4000 - projectile.remaining)) > 1e-7
        : !!projectile)
    )
      throw Error('Saved match contains an invalid Baron attack history.');
    if (impact) {
      const lastPose = impact.frames.at(-1)!;
      if (
        impact.startTick !== stop ||
        (target &&
          (target.team !== impact.targetTeam ||
            target.radius !== impact.targetRadius ||
            impactTargetRig(target) !== impact.targetRig)) ||
        impact.point.x !== last.x ||
        impact.point.y !== last.y ||
        Math.hypot(impact.point.x - impact.frames[0].x, impact.point.y - impact.frames[0].y) >
          impact.targetRadius + 8 + 1e-6 ||
        impact.frames.length !== state.tick - impact.startTick + 1 ||
        (impact.detachedTick !== null &&
          (impact.detachedTick < impact.startTick || impact.detachedTick > state.tick)) ||
        (impact.detachedTick === null &&
          (!target ||
            target.hp <= 0 ||
            lastPose.x !== target.x ||
            lastPose.y !== target.y ||
            lastPose.facing !== target.facing ||
            !sameAnimationTimeline(lastPose.animationTimeline, target.animationTimeline))) ||
        impact.frames.some(
          (frame, index) =>
            frame.tick !== impact.startTick + index ||
            frame.structurePose !== null ||
            !frame.audience.includes(impact.targetTeam) ||
            !validPoseFrame(
              frame,
              impact.targetRig,
              impact.detachedTick === null || frame.tick < impact.detachedTick
            ) ||
            (index > 0 &&
              impact.detachedTick !== null &&
              frame.tick > impact.detachedTick &&
              (!samePose(frame, impact.frames[index - 1]) ||
                frame.audience.join(',') !== impact.frames[index - 1].audience.join(',')))
        )
      )
        throw Error('Saved match contains an invalid Baron attack contact.');
    }
    baronAttackIds.add(visual.id);
  }
  for (const p of state.projectiles) {
    if (p.type !== 'attack') continue;
    const source = unitById.get(p.source);
    if (source?.monster?.species === 'baron') {
      const target = p.target !== null ? unitById.get(p.target) : undefined;
      if (
        !baronAttackIds.has(p.id) ||
        p.team !== 'neutral' ||
        p.speed !== MONSTERS.baron.missileSpeed ||
        p.radius !== 8 ||
        p.remaining > 4000 ||
        p.launchTick === undefined ||
        p.launchTick > state.tick ||
        !p.origin ||
        !target ||
        target.team === 'neutral' ||
        ['turret', 'inhibitor', 'nexus', 'ward'].includes(target.kind)
      )
        throw new Error('Saved match contains an invalid Baron attack projectile.');
    } else if (source?.kind === 'monster' && !grompAttackIds.has(p.id))
      throw new Error('Saved Gromp attack lacks presentation history.');
  }
  const bindingStopIds = new Set<number>();
  for (const flight of state.bindingStops) {
    const source = unitById.get(flight.sourceId);
    const length = Math.hypot(flight.point.x - flight.origin.x, flight.point.y - flight.origin.y);
    const maxFlightTicks = Math.ceil((LUX_BINDING.range / LUX_BINDING.speed) * TICK_RATE);
    if (
      bindingStopIds.has(flight.id) ||
      flight.id >= state.nextId ||
      source?.kind !== 'champion' ||
      source.team !== flight.team ||
      flight.launchTick > flight.stopTick ||
      flight.stopTick > state.tick ||
      flight.stopTick - flight.launchTick > maxFlightTicks ||
      state.tick >= flight.stopTick + LUX_BINDING_STOP_HISTORY_TICKS ||
      length > LUX_BINDING.range + 1e-6 ||
      length > ((flight.stopTick - flight.launchTick + 1) * LUX_BINDING.speed) / TICK_RATE + 1e-6 ||
      (flight.reason === 'range' && Math.abs(length - LUX_BINDING.range) > 1e-6) ||
      state.luxAttackVisuals.some((v) => v.id === flight.id) ||
      state.grompAttackVisuals.some((v) => v.id === flight.id) ||
      state.baronAttackVisuals.some((v) => v.id === flight.id) ||
      state.luxImpactVisuals.some((v) => v.id === flight.id) ||
      state.scoutVisuals.some((v) => v.flight.id === flight.id)
    )
      throw new Error('Saved match contains an invalid Light Binding stop.');
    bindingStopIds.add(flight.id);
  }
  const visualIds = new Set<number>();
  for (const effect of state.scoutVisuals) {
    const f = effect.flight;
    if (
      visualIds.has(f.id) ||
      f.id >= state.nextId ||
      f.launchTick > f.arrivalTick ||
      f.arrivalTick > state.tick ||
      effect.endTick <= state.tick ||
      effect.stopTick !== f.arrivalTick + ASHE_E.visionSeconds * TICK_RATE ||
      effect.endTick !== effect.stopTick + Math.ceil(HAWKSHOT_PRESENTATION_TAIL_SECONDS * TICK_RATE)
    )
      throw new Error('Saved match contains an invalid scout visual lifetime.');
    visualIds.add(f.id);
  }
  const historicalUnitIds = new Set([
    ...(state.ahriEVisuals ?? []).flatMap((r) =>
      r.hit && !state.units.some((u) => u.id === r.hit!.targetId) ? [r.hit.targetId] : []
    ),
    ...(state.ahriRVisuals ?? []).flatMap((r) =>
      r.bursts.flatMap((b) =>
        b.bolts.flatMap((p) =>
          p.hit && !state.units.some((u) => u.id === p.targetId) ? [p.targetId] : []
        )
      )
    ),
  ]);
  const ids = [
    ...state.baronAttackVisuals.filter((v) => v.stopTick !== null),
    ...state.ahriOrbs,
    ...(state.ahriQProjectileVisuals ?? []).filter((r) => r.end !== null),
    ...(state.ahriEVisuals ?? [])
      .filter((r) => r.launch && !state.projectiles.some((p) => p.id === r.launch!.projectileId))
      .map((r) => ({ id: r.launch!.projectileId })),
    ...Array.from(historicalUnitIds, (id) => ({ id })),
    ...state.ahriFoxFires,
    ...(state.ahriWVisuals ?? []).filter((r) => !state.ahriFoxFires.some((c) => c.id === r.id)),
    ...state.ahriRushes,
    ...(state.ahriRVisuals ?? []).filter((r) => !state.ahriRushes.some((g) => g.id === r.id)),
    ...state.ahriEssences,
    ...(state.ahriRecallAudio ?? []),
    ...(state.ahriLifecycleAudio ?? []),
    ...state.units,
    ...state.projectiles,
    ...state.pendingAttackProjectiles,
    ...state.luxBeams,
    ...state.singularities,
    ...state.luxIlluminationVisuals,
    ...state.bindingStops,
  ].map((u) => u.id);
  for (const p of state.pendingAttackProjectiles) {
    if (
      p.type !== 'attack' ||
      !p.empowered ||
      p.flurryShot === undefined ||
      p.flurryShot < 1 ||
      p.target === null ||
      !state.units.some((unit) => unit.id === p.target && unit.team !== p.team) ||
      p.launchTick === undefined ||
      p.launchTick <= state.tick
    )
      throw new Error('Saved match contains an invalid pending flurry.');
  }
  for (const projectile of [...state.projectiles, ...state.pendingAttackProjectiles]) {
    if (
      projectile.critical &&
      !state.units.some(
        (u) => u.id === projectile.source && u.kind === 'champion' && u.team === projectile.team
      )
    )
      throw new Error('Saved match contains an invalid critical projectile source.');
    if (projectile.type === 'charm') {
      const p = projectile,
        source = unitById.get(p.source),
        owner = [state.player, ...state.otherChampions].find((o) => o.id === p.source),
        launch = p.launchTick,
        origin = p.origin,
        travelled =
          launch === undefined
            ? NaN
            : ((state.tick - launch + 1) * AHRI_E.missile.speed) / TICK_RATE,
        previousTravel = Math.max(0, travelled - AHRI_E.missile.speed / TICK_RATE);
      if (
        !source ||
        source.champion !== 'ahri' ||
        source.team !== p.team ||
        !owner ||
        owner.spellRanks.e < p.charmRank! ||
        launch === undefined ||
        launch > state.tick ||
        !origin ||
        travelled >= AHRI_E_POLICY.range ||
        p.target !== null ||
        p.volleyId !== null ||
        p.empowered !== undefined ||
        p.flurryShot !== undefined ||
        p.damage < AHRI_E.damageByRank[p.charmRank! - 1] ||
        p.speed !== AHRI_E.missile.speed ||
        p.radius !== AHRI_E_POLICY.radius ||
        Math.abs(Math.hypot(p.direction.x, p.direction.y) - 1) > 1e-8 ||
        Math.abs(p.remaining - (AHRI_E_POLICY.range - travelled)) > 1e-6 ||
        Math.hypot(
          p.x - origin.x - p.direction.x * travelled,
          p.y - origin.y - p.direction.y * travelled
        ) > 1e-6 ||
        Math.hypot(
          p.previous.x - origin.x - p.direction.x * previousTravel,
          p.previous.y - origin.y - p.direction.y * previousTravel
        ) > 1e-6
      )
        throw new Error('Saved match contains invalid Charm flight.');
    }
    if (projectile.type === 'zenith') {
      const source = unitById.get(projectile.source);
      const owner = [state.player, ...state.otherChampions].find((o) => o.id === projectile.source);
      const z = projectile.zenith!,
        origin = projectile.origin!,
        launch = projectile.launchTick!;
      const total = LEONA_SPELLS.e.missile.castRange;
      const travelled = ((state.tick - launch + 1) * LEONA_SPELLS.e.missile.speed) / TICK_RATE;
      const expectedLast =
        z.hits
          .slice()
          .reverse()
          .find((hit) => state.units.some((u) => u.id === hit && u.kind === 'champion')) ?? null;
      const last =
        z.lastChampionId === null
          ? null
          : ((u) => (u?.kind === 'champion' ? u : undefined))(unitById.get(z.lastChampionId));
      if (
        source?.champion !== 'leona' ||
        source.team !== projectile.team ||
        !owner ||
        z.rank > owner.spellRanks.e ||
        state.winner !== null ||
        launch > state.tick ||
        launch !== z.castTick + LEONA_COMBAT_POLICY.zenithWindupTicks ||
        projectile.speed !== LEONA_SPELLS.e.missile.speed ||
        projectile.radius !== LEONA_COMBAT_POLICY.zenithRadius ||
        travelled >= total - 1e-8 ||
        Math.abs(projectile.remaining - (total - travelled)) > 1e-6 ||
        Math.abs(Math.hypot(projectile.direction.x, projectile.direction.y) - 1) > 1e-6 ||
        Math.hypot(
          projectile.x - origin.x - projectile.direction.x * travelled,
          projectile.y - origin.y - projectile.direction.y * travelled
        ) > 1e-6 ||
        Math.hypot(
          projectile.previous.x -
            origin.x -
            projectile.direction.x * (travelled - projectile.speed / TICK_RATE),
          projectile.previous.y -
            origin.y -
            projectile.direction.y * (travelled - projectile.speed / TICK_RATE)
        ) > 1e-6 ||
        z.lastChampionId !== expectedLast ||
        new Set(z.hits).size !== z.hits.length ||
        z.hits.some(
          (hit) =>
            hit >= state.nextId ||
            [
              ...state.projectiles,
              ...state.pendingAttackProjectiles,
              ...state.luxBeams,
              ...state.singularities,
            ].some((p) => p.id === hit) ||
            hit === source.id ||
            state.units.some(
              (u) =>
                u.id === hit &&
                (u.team === source.team || isStructureKind(u.kind) || u.kind === 'ward')
            )
        ) ||
        (z.lastChampionId !== null &&
          (!last || last.team === source.team || !z.hits.includes(last.id))) ||
        state.projectiles.some(
          (p) => p.id !== projectile.id && p.type === 'zenith' && p.source === source.id
        ) ||
        owner.leonaEWindup ||
        owner.leonaDash
      )
        throw new Error('Saved match contains invalid Zenith flight.');
    }
    const flight = projectile.prismatic;
    if (flight) {
      const source = unitById.get(projectile.source);
      const out = flight.phase === 'out';
      if (
        source?.champion !== 'lux' ||
        source.team !== projectile.team ||
        projectile.launchTick !== flight.castTick + LUX_W.castSeconds * TICK_RATE ||
        projectile.launchTick > state.tick ||
        projectile.remaining <= 0 ||
        projectile.remaining > (out ? LUX_W.range : LUX_W.returnRange) ||
        projectile.speed < (out ? LUX_W.outwardMinimumSpeed : LUX_W.returnSpeed) ||
        projectile.speed > (out ? LUX_W.outwardSpeed : LUX_W.returnMaximumSpeed) ||
        flight.hitsOut[0] !== source.id ||
        flight.hitsReturn.includes(source.id) ||
        (out && flight.hitsReturn.length !== 0) ||
        [flight.hitsOut, flight.hitsReturn].some(
          (hits) =>
            new Set(hits).size !== hits.length ||
            hits.some(
              (hit) =>
                !state.units.some(
                  (u) => u.id === hit && u.kind === 'champion' && u.team === source.team
                )
            )
        )
      )
        throw new Error('Saved prismatic flight contains invalid participants or trajectory.');
    }
    if (
      projectile.type === 'binding' &&
      (!state.units.some(
        (u) => u.id === projectile.source && u.kind === 'champion' && u.team === projectile.team
      ) ||
        projectile.bindingHits!.some(
          (hit) =>
            hit >= state.nextId ||
            [
              ...state.projectiles,
              ...state.pendingAttackProjectiles,
              ...state.luxBeams,
              ...state.singularities,
            ].some((p) => p.id === hit) ||
            hit === projectile.source ||
            state.units.some(
              (u) =>
                u.id === hit &&
                (u.team === projectile.team || ['turret', 'nexus', 'inhibitor'].includes(u.kind))
            )
        ))
    )
      throw new Error('Saved binding contains invalid participants.');
    if (
      projectile.empowered &&
      unitById.get(projectile.source)?.champion !== 'ashe'
    )
      throw new Error('Saved empowered attack lacks an Ashe champion source.');
  }
  if (new Set(ids).size !== ids.length || ids.some((value) => value >= state.nextId))
    throw new Error('Saved match contains invalid entity identities.');
  for (const beam of state.luxBeams) {
    if (
      !state.units.some(
        (u) => u.id === beam.sourceId && u.champion === 'lux' && u.team === beam.team
      ) ||
      beam.startTick > state.tick ||
      state.tick >= beam.startTick + LUX_R.presentationSeconds * TICK_RATE ||
      Math.abs(
        Math.hypot(beam.point.x - beam.origin.x, beam.point.y - beam.origin.y) - LUX_R.range
      ) > 1e-6
    )
      throw new Error('Saved match contains an invalid Lux beam.');
  }
  const hero = unitById.get(state.player.id);
  const singularityOwners = new Set<number>();
  for (const zone of state.singularities) {
    const source = unitById.get(zone.sourceId);
    const arrived = zone.arrivalTick !== null;
    if (!arrived) {
      const length = Math.hypot(zone.point.x - zone.origin.x, zone.point.y - zone.origin.y);
      const travelled = ((state.tick - zone.launchTick + 1) * LUX_E.movementSpeed) / TICK_RATE;
      const fraction = length ? Math.min(1, travelled / length) : 1;
      if (
        travelled >= length - 1e-8 ||
        Math.hypot(
          zone.x - (zone.origin.x + (zone.point.x - zone.origin.x) * fraction),
          zone.y - (zone.origin.y + (zone.point.y - zone.origin.y) * fraction)
        ) > 1e-6
      )
        throw new Error('Saved Lucent flight has an invalid position.');
    }
    if (
      source?.champion !== 'lux' ||
      source.team !== zone.team ||
      (state.winner !== null && zone.detonatedTick === null) ||
      zone.launchTick > state.tick ||
      Math.hypot(zone.point.x - zone.origin.x, zone.point.y - zone.origin.y) >
        LUX_E.castRange + 1e-6 ||
      !LUX_E.slowPercent.some(
        (value) => Math.abs(zone.slowMultiplier - (1 - value / 100)) < 1e-8
      ) ||
      (arrived
        ? zone.arrivalTick! < zone.launchTick ||
          zone.arrivalTick! > state.tick ||
          zone.endTick !== zone.arrivalTick! + LUX_E.zoneSeconds * TICK_RATE ||
          zone.x !== zone.point.x ||
          zone.y !== zone.point.y
        : zone.endTick !== null || zone.detonatedTick !== null) ||
      (zone.detonatedTick !== null
        ? !arrived ||
          zone.detonatedTick < zone.arrivalTick! ||
          zone.detonatedTick > state.tick ||
          zone.detonatedTick > zone.endTick! ||
          state.tick >= zone.detonatedTick + LUX_E_POLICY.presentationSeconds * TICK_RATE
        : (arrived && zone.endTick! <= state.tick) || singularityOwners.has(zone.sourceId))
    )
      throw new Error('Saved match contains an invalid Lucent Singularity.');
    if (zone.detonatedTick === null) singularityOwners.add(zone.sourceId);
  }
  validateLuxEHits(state);
  validateLuxEAudio(state);
  validateCharmAudio(state);
  validateOrbAudio(state);
  validateFoxFireAudio(state);
  validateSpiritRushAudio(state);
  validatePassiveAudio(state);
  validateAhriAttackAudio(state);
  validateAhriLifecycleAudio(state);
  validateAhriRecallAudio(state);
  validateAhriQCastVisuals(state);
  validateQProjectileVisuals(state, unitById);
  validateWVisuals(state);
  validateEVisuals(state, battlefield.publicRift === true);
  if (!hero || hero.kind !== 'champion' || hero.team !== 'blue')
    throw new Error('Saved match is missing its player.');
  for (const target of state.units) {
    const burn = target.cinderBurn;
    const burner = burn && unitById.get(burn.sourceId);
    if (
      burn &&
      (!burner ||
        burner.kind !== 'champion' ||
        burner.team === target.team ||
        target.deadAt !== null ||
        ['turret', 'inhibitor', 'nexus'].includes(target.kind) ||
        burn.phaseTick > burn.appliedTick ||
        burn.appliedTick > state.tick ||
        burn.endTick <= state.tick ||
        burn.endTick !== burn.appliedTick + CINDER_BURN_TICKS ||
        burn.nextTick !==
          burn.phaseTick +
            (Math.floor((state.tick - burn.phaseTick) / CINDER_BURN_INTERVAL) + 1) *
              CINDER_BURN_INTERVAL)
    )
      throw new Error('Saved match contains invalid Cinders burn clocks or ownership.');
    if (target.slows.length) {
      const slows = new Set<string>();
      for (const slow of target.slows) {
        const source = unitById.get(slow.sourceId);
        const key = `${slow.sourceId}:${slow.kind}`;
        const extra = isExtraSlowKind(slow.kind) ? EXTRA_SLOW_POLICY[slow.kind] : null;
        if (
          !source ||
          source.team === target.team ||
          source.kind !== 'champion' ||
          (!extra &&
            slow.kind !== 'cinders' &&
            slow.kind !== 'smite' &&
            slow.kind !== 'scorchclaw' &&
            slow.kind !== 'original' &&
            source.champion !==
              (slow.kind === 'lucent' ? 'lux' : slow.kind === 'solar-flare' ? 'leona' : 'ashe')) ||
          target.deadAt !== null ||
          ['turret', 'inhibitor', 'nexus'].includes(target.kind) ||
          slow.startTick > state.tick + (extra?.delay ?? 0) ||
          slow.endTick <= state.tick ||
          (extra !== null &&
            ((extra.champion !== null && source.champion !== extra.champion) ||
              (slow.kind === 'hextech-soul' &&
                (target.kind !== 'champion' ||
                  state.riftObjectives?.dragon.soulTeam !== source.team ||
                  state.riftObjectives.dragon.soulElement !== 'hextech')) ||
              slow.endTick !== slow.startTick + extra.duration ||
              slow.startMultiplier !== extra.multiplier ||
              slow.endMultiplier !== extra.multiplier)) ||
          (slow.kind === 'original' &&
            (!isOriginalChampion(source.champion) ||
              slow.startMultiplier !== ORIGINAL_SLOW_MULTIPLIER ||
              slow.endMultiplier !== ORIGINAL_SLOW_MULTIPLIER ||
              !Object.values(ORIGINAL_LINEUP[source.champion].spells).some(
                (spell) => spell.slow !== undefined && slow.endTick - slow.startTick <= spell.slow
              ))) ||
          (slow.kind === 'solar-flare' &&
            (![state.player, ...state.otherChampions].find((o) => o.id === source.id)?.spellRanks
              .r ||
              slow.endTick - slow.startTick >
                Math.round(LEONA_SPELLS.r.crowdControlSeconds * TICK_RATE) ||
              slow.startMultiplier !== 1 - LEONA_SPELLS.r.slowFraction ||
              slow.endMultiplier !== slow.startMultiplier)) ||
          (slow.kind === 'scorchclaw' &&
            (!state.companions.some(
              (p) =>
                p.ownerId === source.id &&
                p.passive?.kind === 'scorchclaw' &&
                p.fullGrownTick !== null &&
                p.fullGrownTick <= slow.startTick
            ) ||
              slow.startMultiplier !== 1 - COMPANION_PASSIVES.scorchclaw.slowFraction ||
              slow.endMultiplier !== 1 ||
              slow.endTick - slow.startTick > COMPANION_PASSIVES.scorchclaw.slowTicks)) ||
          (slow.kind === 'smite' &&
            (!state.companions.some((p) => p.ownerId === source.id && companionStage(p.fed) > 0) ||
              slow.startMultiplier !== 0.8 ||
              slow.endMultiplier !== 0.8 ||
              slow.endTick - slow.startTick > 120)) ||
          (slow.kind === 'cinders' &&
            (slow.endTick - slow.startTick > CREST_OF_CINDERS.slowDurationSeconds * TICK_RATE ||
              slow.endMultiplier !== slow.startMultiplier ||
              !CREST_OF_CINDERS.slowTiers.some(
                (t) =>
                  slow.startMultiplier ===
                  1 - (isMeleeChampion(source.champion) ? t.melee : t.ranged)
              ))) ||
          slows.has(key)
        )
          throw new Error('Saved match contains invalid independent slows.');
        slows.add(key);
      }
    }
    if (target.shields.length) {
      if (!Number.isFinite(target.shields.reduce((sum, shield) => sum + shield.amount, 0)))
        throw new Error('Saved match contains excessive shields.');
      const prismaticGrants = new Set<string>();
      let mossGrants = 0;
      for (const shield of target.shields) {
        const key = `${shield.sourceId}:${shield.prismaticCastTick}`;
        const source = unitById.get(shield.sourceId);
        if (
          target.kind !== 'champion' ||
          target.deadAt !== null ||
          !source ||
          source.kind !== 'champion' ||
          source.team !== target.team ||
          (shield.companionGrantTick !== undefined &&
            (++mossGrants > 1 ||
              shield.prismaticCastTick !== undefined ||
              source.id !== target.id ||
              shield.endTick !== Number.MAX_SAFE_INTEGER ||
              shield.companionGrantTick > state.tick ||
              !state.companions.some(
                (p) =>
                  p.ownerId === target.id &&
                  p.passive?.kind === 'mosstomper' &&
                  p.fullGrownTick !== null &&
                  p.fullGrownTick <= shield.companionGrantTick!
              ) ||
              shield.amount >
                mosstomperShield(
                  [state.player, ...state.otherChampions].find((p) => p.id === target.id)!.level
                ))) ||
          shield.endTick <= state.tick ||
          (shield.prismaticCastTick !== undefined &&
            (source.champion !== 'lux' ||
              shield.prismaticCastTick > state.tick ||
              shield.endTick > state.tick + LUX_W.shieldSeconds * TICK_RATE ||
              prismaticGrants.has(key)))
        )
          throw new Error('Saved match contains an invalid shield.');
        if (shield.prismaticCastTick !== undefined) prismaticGrants.add(key);
      }
    }
    if (target.scorchclawBurns.length) {
      const scorchedBy = new Set<number>();
      for (const burn of target.scorchclawBurns) {
        const source = unitById.get(burn.sourceId),
          companion = state.companions.find((p) => p.ownerId === burn.sourceId),
          interval = COMPANION_PASSIVE_POLICY.burnIntervalTicks;
        if (
          !source ||
          source.kind !== 'champion' ||
          source.team === target.team ||
          !companion ||
          companion.passive?.kind !== 'scorchclaw' ||
          burn.startTick < companion.fullGrownTick! ||
          scorchedBy.has(source.id) ||
          target.deadAt !== null ||
          ['turret', 'inhibitor', 'nexus'].includes(target.kind) ||
          (target.kind === 'monster' && target.monster.phase === 'returning') ||
          burn.startTick > state.tick ||
          burn.endTick <= state.tick ||
          burn.endTick !== burn.startTick + COMPANION_PASSIVES.scorchclaw.burnTicks ||
          burn.nextTick > burn.endTick ||
          burn.nextTick !==
            burn.startTick +
              (Math.floor((state.tick - burn.startTick) / interval) + 1) * interval ||
          burn.damagePerTick !==
            (burn.capturedMaxHp * COMPANION_PASSIVES.scorchclaw.healthFraction) /
              (COMPANION_PASSIVES.scorchclaw.burnTicks / interval)
        )
          throw new Error('Saved Scorchclaw contains invalid burn ownership, damage or clocks.');
        scorchedBy.add(source.id);
      }
    }
    if (target.sunlight) {
      const mark = target.sunlight,
        source = unitById.get(mark.sourceId);
      if (
        !source ||
        source.champion !== 'leona' ||
        source.team === target.team ||
        target.deadAt !== null ||
        state.winner !== null ||
        isStructureKind(target.kind) ||
        target.kind === 'ward' ||
        (target.kind === 'monster' && target.monster?.phase === 'returning') ||
        mark.startTick > state.tick ||
        mark.endTick <= state.tick ||
        mark.endTick !== mark.startTick + Math.round(LEONA_SUNLIGHT.markSeconds * TICK_RATE)
      )
        throw new Error('Saved match contains invalid Sunlight ownership or timing.');
    }
    if (target.illumination.length) {
      const sources = new Set<number>();
      for (const mark of target.illumination) {
        const source = unitById.get(mark.sourceId);
        if (
          !source ||
          source.champion !== 'lux' ||
          source.team === target.team ||
          target.deadAt !== null ||
          ['turret', 'inhibitor', 'nexus'].includes(target.kind) ||
          sources.has(mark.sourceId) ||
          mark.endTick <= state.tick ||
          mark.endTick > state.tick + LUX_ILLUMINATION.durationSeconds * TICK_RATE
        )
          throw new Error('Saved match contains invalid Illumination marks.');
        sources.add(mark.sourceId);
      }
    }
    if (target.garenEShreds.length) {
      const shredSources = new Set<number>();
      for (const shred of target.garenEShreds) {
        const source = unitById.get(shred.sourceId);
        if (
          target.kind !== 'champion' ||
          target.deadAt !== null ||
          source?.champion !== 'garen' ||
          source.team === target.team ||
          ![state.player, ...state.otherChampions].some(
            (owner) => owner.id === source.id && owner.spellRanks.e > 0
          ) ||
          shredSources.has(shred.sourceId) ||
          shred.startTick > state.tick ||
          shred.endTick <= state.tick ||
          shred.endTick !== shred.startTick + Math.round(GAREN_E.shredSeconds * TICK_RATE)
        )
          throw new Error('Saved match contains invalid Judgment armor reduction.');
        shredSources.add(shred.sourceId);
      }
    }
  }
  const owners = [state.player, ...state.otherChampions];
  const nonUnitIds = ids.filter((id) => !unitById.has(id) && !historicalUnitIds.has(id));
  validateDoubleStrikes(owners, state.units, state.tick, state.winner);
  validateWujuStyles(owners, state.units, state.tick, state.winner);
  validateMeditates(owners, state.units, state.tick, state.winner);
  validateHighlanders(owners, state.units, state.tick, state.winner);
  validateAlphaStrikes(owners, state.units, state.tick, state.winner, state.nextId);
  validateEssences(
    state.ahriCounters,
    state.ahriEssences,
    state.units,
    owners,
    state.tick,
    state.nextId,
    state.winner,
    nonUnitIds
  );
  validateSpiritRushes(
    state.ahriRushes,
    state.units,
    owners,
    state.tick,
    state.nextId,
    state.winner,
    nonUnitIds,
    state.ahriEssences
  );
  validateRVisuals(state, nonUnitIds);
  validateFoxFireCasts(
    state.ahriFoxFires,
    state.units,
    owners,
    state.tick,
    state.nextId,
    state.winner
  );
  for (const orb of state.ahriOrbs) {
    const source = unitById.get(orb.sourceId);
    const owner = owners.find((state) => state.id === orb.sourceId);
    const age = (orb.lastTick - orb.launchTick + 1) / TICK_RATE;
    if (
      !source ||
      source.champion !== 'ahri' ||
      source.team !== orb.team ||
      !owner ||
      orb.rank > owner.spellRanks.q ||
      orb.launchTick > state.tick ||
      orb.launchTick === 0 ||
      orb.lastTick !== state.tick ||
      state.winner !== null ||
      state.tick - orb.launchTick >= AHRI_Q_POLICY.maximumFlightTicks ||
      Math.abs(Math.hypot(orb.direction.x, orb.direction.y) - 1) > 1e-6 ||
      orb.damage < AHRI_Q.namedDamageByRank[orb.rank - 1] ||
      Math.hypot(orb.position.x - orb.previous.x, orb.position.y - orb.previous.y) >
        AHRI_Q.returning.maximumSpeed / TICK_RATE + 1e-6
    )
      throw new Error('Saved match contains invalid Ahri orb ownership, clocks or motion.');
    for (const hits of [orb.outwardHits, orb.returnHits]) {
      if (
        new Set(hits).size !== hits.length ||
        hits.some(
          (id) =>
            id >= state.nextId ||
            state.units.some(
              (unit) =>
                unit.id === id &&
                (unit.team === orb.team ||
                  ['turret', 'nexus', 'inhibitor', 'ward'].includes(unit.kind))
            )
        )
      )
        throw new Error('Saved match contains invalid Ahri per-leg contacts.');
    }
    if (age <= AHRI_Q_OUTWARD_SECONDS) {
      const at = (seconds: number) => {
        const travel = acceleratingMotion(seconds, AHRI_Q.outward).distance;
        return {
          x: orb.origin.x + orb.direction.x * travel,
          y: orb.origin.y + orb.direction.y * travel,
        };
      };
      const expected = at(age),
        previous = at(Math.max(0, age - 1 / TICK_RATE));
      if (
        orb.returnHits.length ||
        Math.hypot(orb.position.x - expected.x, orb.position.y - expected.y) > 1e-6 ||
        Math.hypot(orb.previous.x - previous.x, orb.previous.y - previous.y) > 1e-6
      )
        throw new Error('Saved match contains invalid Ahri outward path.');
    }
  }
  for (const owner of owners) {
    if (unitById.get(owner.id)?.champion === 'ahri') {
      if (
        owner.skillPoints +
          owner.spellRanks.q +
          owner.spellRanks.w +
          owner.spellRanks.e +
          owner.spellRanks.r !==
          Math.min(MAX_LEVEL, owner.level) ||
        (['q', 'w', 'e', 'r'] as const).some(
          (ability) => !owner.spellRanks[ability] && owner.cooldowns[ability] !== 0
        ) ||
        (owner.castAnimation !== null &&
          (!['q', 'w', 'e', 'r'].includes(owner.castAnimation.ability) ||
            !owner.spellRanks[owner.castAnimation.ability])) ||
        (owner.pendingCast !== null && !['q', 'w', 'e'].includes(owner.pendingCast.ability))
      )
        throw new Error('Saved match contains unfinished Ahri spell state.');
    }
  }
  for (const owner of owners)
    if (unitById.get(owner.id)?.champion === 'masteryi') {
      if (
        owner.skillPoints +
          owner.spellRanks.q +
          owner.spellRanks.e +
          owner.spellRanks.w +
          owner.spellRanks.r !==
          Math.min(MAX_LEVEL, owner.level) ||
        (owner.spellRanks.r > 0 && owner.level < 6 + (owner.spellRanks.r - 1) * 5) ||
        (!owner.spellRanks.r && owner.cooldowns.r !== 0) ||
        (['q', 'w', 'e'] as const).some(
          (a) =>
            (owner.spellRanks[a] > 0 && owner.level < 1 + (owner.spellRanks[a] - 1) * 2) ||
            (!owner.spellRanks[a] && owner.cooldowns[a] !== 0)
        ) ||
        owner.castAnimation !== null ||
        owner.pendingCast !== null
      )
        throw new Error('Saved match contains unfinished Master Yi spell state.');
    }
  const ownerIds = new Set(owners.map((p) => p.id));
  if (state.battlefield === 'rift') {
    for (const owner of owners) {
      if (
        owner.skillPoints + Object.values(owner.spellRanks).reduce((sum, rank) => sum + rank, 0) !==
        Math.min(MAX_LEVEL, owner.level)
      )
        throw new Error('Saved match contains an invalid skill-point budget.');
      for (const ability of ['q', 'w', 'e', 'r'] as const) {
        const rank = owner.spellRanks[ability];
        const minimum = ability === 'r' ? 6 + (rank - 1) * 5 : 1 + (rank - 1) * 2;
        if (rank > 0 && owner.level < minimum)
          throw new Error('Saved match contains a rank unavailable at its champion level.');
      }
      if (owner.spellRanks.e === 0 && owner.eCharges !== 0)
        throw new Error('Saved match grants charges to unlearned Hawkshot.');
    }
  }
  const champions = state.units.filter((u) => u.kind === 'champion');
  const championById = new Map<number, (typeof state.units)[number]>();
  for (let i = 0; i < champions.length; i++) championById.set(champions[i].id, champions[i]);
  if (
    ownerIds.size !== owners.length ||
    owners.length !== champions.length ||
    champions.some((u) => !ownerIds.has(u.id))
  )
    throw new Error('Saved match contains invalid champion ownership.');
  if (state.matchMode === 'lanes') {
    for (const team of ['blue', 'red'] as const) {
      const teamOwners = owners.filter((o) => championById.get(o.id)?.team === team);
      if (
        teamOwners.length !== 5 ||
        MATCH_ROLES.some((role) => teamOwners.filter((o) => o.role === role).length !== 1)
      )
        throw new Error('Saved match has invalid five-position assignments.');
    }
  }
  if ((state.matchMode === 'lanes') !== (state.teamPlans !== null))
    throw new Error('Saved match has no matching team strategy state.');
  if (state.teamPlans)
    for (const team of ['blue', 'red'] as const) {
      const plan = state.teamPlans[team];
      if (
        plan.nextThinkTick < state.tick ||
        plan.nextThinkTick > state.tick + BOT_TEAM_POLICY.thinkTicks ||
        new Set(plan.assignments.map((g) => g.unitId)).size !== plan.assignments.length
      )
        throw new Error('Saved team strategy has invalid refresh or assignment clocks.');
      for (const g of plan.assignments) {
        const actor = championById.get(g.unitId),
          target = unitById.get(g.targetId);
        const validTarget =
          g.kind === 'defend'
            ? !!target && target.team === team && !!target.structure
            : g.kind === 'push' || g.kind === 'advance'
              ? !!target && target.team !== team && !!target.structure
              : g.kind === 'gank'
                ? !!target && target.team !== team && target.kind === 'champion'
                : g.kind === 'baron' || g.kind === 'baron-rally'
                  ? !!objective &&
                    actor?.ai &&
                    g.targetId < state.nextId &&
                    g.point.x === RIFT_BARON.point.x &&
                    g.point.y === RIFT_BARON.point.y &&
                    (!target || target.monster?.species === 'baron')
                  : g.kind === 'epic' || g.kind === 'epic-rally'
                    ? !!state.riftObjectives &&
                      actor?.ai &&
                      g.targetId < state.nextId &&
                      (!target ||
                        (target.kind === 'monster' &&
                          (target.monster.species === 'elder-dragon' ||
                            target.monster.species.startsWith('dragon-') ||
                            target.monster.species === 'riftherald' ||
                            target.monster.species === 'voidgrub')))
                    : g.targetId < state.nextId &&
                      (!target ||
                        (target.kind === 'monster' && target.monster.species === 'scuttler'));
        if (
          !actor ||
          actor.team !== team ||
          (g.kind === 'advance' && !actor.ai) ||
          !validTarget ||
          g.issuedTick > g.observedTick ||
          g.observedTick > state.tick ||
          g.expiresTick !== g.observedTick + BOT_TEAM_POLICY.memoryTicks ||
          g.expiresTick <= state.tick ||
          Math.abs(g.point.x) > battlefield.half ||
          Math.abs(g.point.y) > battlefield.half
        )
          throw new Error('Saved team strategy has invalid targets or observed memory.');
      }
    }
  for (const owner of owners) {
    const champion = championById.get(owner.id)!;
    if (state.matchMode === 'lanes' && champion.ai && owner.role !== 'jungle') {
      const laneName = owner.role === 'carry' || owner.role === 'support' ? 'bot' : owner.role;
      if (champion.lane !== battlefield.lanes.findIndex((lane) => lane.name === laneName))
        throw new Error('Saved lane role has an invalid assignment.');
    }
    const route = jungleRoute(champion.team as Team);
    if (
      (owner.role === 'jungle') !== (owner.jungle !== null) ||
      (owner.jungle &&
        (champion.lane !== null ||
          (champion.ai && !Object.values(owner.summoners).includes('smite')) ||
          owner.jungle.quietSince > state.tick ||
          (owner.jungle.camp !== null && owner.jungle.camp !== route[owner.jungle.cursor].id) ||
          new Set(owner.jungle.observations.map((o) => o.camp)).size !==
            owner.jungle.observations.length ||
          owner.jungle.observations.some(
            (o) =>
              !route.some((c) => c.id === o.camp) ||
              o.seenTick > state.tick ||
              o.retryTick !== o.seenTick + JUNGLE_BOT_POLICY.scoutRetryTicks
          )))
    )
      throw new Error('Saved jungle role has invalid observation history.');
    const equippedSmite = Object.values(owner.summoners).includes('smite');
    if (
      owner.summoners.d === owner.summoners.f ||
      equippedSmite !== (owner.smite !== null) ||
      (owner.smite &&
        (owner.smite.charges === SUMMONER_SMITE.maxCharges
          ? owner.smite.rechargeTick !== null
          : owner.smite.rechargeTick === null ||
            owner.smite.rechargeTick <= state.tick ||
            owner.smite.rechargeTick > state.tick + SUMMONER_SMITE.rechargeSeconds * TICK_RATE))
    )
      throw new Error('Saved match contains invalid summoner loadout or Smite charges.');
    const contributors = new Set<number>();
    let previousDamageTick = -1;
    for (const contribution of owner.damageContributors) {
      const source = championById.get(contribution.sourceId);
      const credit =
        contribution.creditSourceId === undefined
          ? undefined
          : championById.get(contribution.creditSourceId);
      if (
        !source ||
        source.team === champion.team ||
        contributors.has(source.id) ||
        contribution.lastDamageTick < previousDamageTick ||
        contribution.lastDamageTick > state.tick ||
        (champion.deadAt !== null && contribution.lastDamageTick > champion.deadAt) ||
        (contribution.creditSourceId !== undefined &&
          (source.champion !== 'leona' ||
            !credit ||
            credit.id === source.id ||
            credit.team !== source.team))
      )
        throw new Error('Saved match contains invalid damage contributions.');
      contributors.add(source.id);
      previousDamageTick = contribution.lastDamageTick;
    }
    const markSources = new Set<number>();
    for (const entry of owner.alphaMarkContributors) {
      const source = championById.get(entry.sourceId);
      const sourceState = owners.find((s) => s.id === entry.sourceId);
      if (
        !source ||
        source.champion !== 'masteryi' ||
        !sourceState?.spellRanks.q ||
        source.team === champion.team ||
        markSources.has(source.id) ||
        entry.lastMarkTick > state.tick ||
        (champion.deadAt !== null && entry.lastMarkTick > champion.deadAt)
      )
        throw new Error('Saved match contains invalid Alpha Strike assist contributions.');
      markSources.add(source.id);
    }
    const revealers = new Set<number>();
    const supporters = new Set<number>();
    for (const entry of owner.supportContributors) {
      const source = championById.get(entry.sourceId);
      if (
        !source ||
        source.id === champion.id ||
        source.team !== champion.team ||
        supporters.has(source.id) ||
        entry.lastSupportTick > state.tick ||
        (champion.deadAt !== null && entry.lastSupportTick > champion.deadAt)
      )
        throw new Error('Saved match contains invalid support contributions.');
      supporters.add(source.id);
    }
    for (const entry of owner.revealContributors) {
      const source = championById.get(entry.sourceId);
      if (
        !source ||
        source.team === champion.team ||
        revealers.has(source.id) ||
        entry.lastRevealTick > state.tick ||
        (champion.deadAt !== null && entry.lastRevealTick > champion.deadAt)
      )
        throw new Error('Saved match contains invalid reveal contributions.');
      revealers.add(source.id);
    }
    if (
      champion.champion !== 'ashe' &&
      (owner.qStacks !== 0 ||
        owner.qUntil !== 0 ||
        owner.qStackExpiry !== 0 ||
        owner.eCharges !== 0 ||
        owner.eRechargeTick !== null)
    )
      throw new Error('Saved match contains champion-incompatible spell state.');
    if (
      champion.champion === 'ashe' &&
      owner.spellRanks.e > 0 &&
      (owner.eCharges === ASHE_E.maximumCharges) !== (owner.eRechargeTick === null)
    )
      throw new Error('Saved Hawkshot has invalid recharge state.');
    const enlighten = owner.enlighten;
    const blue = owner.blueBuff;
    const red = owner.redBuff;
    if (
      owner.redBuffHealReadyTick > state.tick + RED_HEAL_LOCKOUT_TICKS ||
      (red &&
        (red.startTick > state.tick ||
          red.endTick <= state.tick ||
          red.endTick !== red.startTick + RED_BUFF_DURATION_TICKS ||
          red.nextRegenTick !==
            red.startTick +
              (Math.floor((state.tick - red.startTick) / RED_BUFF_REGEN_TICKS) + 1) *
                RED_BUFF_REGEN_TICKS))
    )
      throw new Error('Saved match contains invalid Crest of Cinders clocks.');
    if (
      blue &&
      (blue.startTick > state.tick ||
        blue.endTick <= state.tick ||
        blue.endTick !== blue.startTick + BLUE_BUFF_DURATION_TICKS ||
        blue.nextRegenTick !==
          blue.startTick +
            (Math.floor((state.tick - blue.startTick) / BLUE_BUFF_REGEN_TICKS) + 1) *
              BLUE_BUFF_REGEN_TICKS)
    )
      throw new Error('Saved match contains invalid Crest of Insight clocks.');
    if (
      enlighten &&
      (champion.deadAt !== null ||
        enlighten.startTick > state.tick ||
        enlighten.endTick <= state.tick ||
        enlighten.endTick !== enlighten.startTick + LOST_CHAPTER.durationSeconds * TICK_RATE)
    )
      throw new Error('Saved match contains invalid Enlighten restoration.');
    if (isOriginalChampion(champion.champion)) {
      const original = owner.original;
      const spells = ORIGINAL_LINEUP[champion.champion].spells;
      if (
        !battlefield.publicRift ||
        !original ||
        (original.hits === 0
          ? original.hitExpiry !== 0
          : original.hitExpiry < state.tick ||
            original.hitExpiry > state.tick + ORIGINAL_PASSIVE_EXPIRY) ||
        original.casts.filter((cast) => cast.phase === 'windup').length > 1 ||
        original.casts.some((cast, index) => {
          const spell = spells[cast.slot];
          const extent = Math.hypot(cast.point.x - cast.origin.x, cast.point.y - cast.origin.y);
          return (
            cast.rank > owner.spellRanks[cast.slot] ||
            cast.startTick > state.tick ||
            cast.releaseTick !== cast.startTick + spell.windup ||
            (cast.phase === 'windup' && cast.releaseTick <= state.tick && !state.winner) ||
            (cast.phase === 'impact' && cast.releaseTick > state.tick) ||
            (!state.winner && cast.releaseTick + ORIGINAL_EFFECT_TICKS <= state.tick) ||
            (index > 0 && cast.startTick <= original.casts[index - 1].startTick) ||
            Math.abs(cast.origin.x) > battlefield.half ||
            Math.abs(cast.origin.y) > battlefield.half ||
            (spell.shape === 'line'
              ? Math.abs(extent - spell.range) > 1e-6
              : spell.shape !== 'self' && extent > spell.range + 2)
          );
        })
      )
        throw new Error('Saved match contains invalid original champion state.');
    } else if (owner.original)
      throw new Error('Saved match contains original champion state on another champion.');
    const compatibleCast = (ability: string) =>
      champion.champion === 'ahri' ||
      champion.champion === 'darius' ||
      champion.champion === 'vi' ||
      champion.champion === 'ezreal' ||
      champion.champion === 'morgana' ||
      isOriginalChampion(champion.champion)
        ? ability === 'q' || ability === 'w' || ability === 'e' || ability === 'r'
        : champion.champion === 'leona'
          ? ['w', 'e', 'r'].includes(ability)
          : champion.champion === 'lux'
            ? ['q', 'w', 'e', 'r'].includes(ability)
            : champion.champion === 'garen'
              ? ability === 'r'
              : champion.champion === 'ashe' && ability !== 'q';
    const spin = owner.garenE;
    const visual = owner.garenEVisual;
    if (visual) {
      if (
        champion.champion !== 'garen' ||
        !owner.spellRanks.e ||
        visual.startTick > state.tick ||
        (visual.stopTick === null
          ? !spin || spin.startTick !== visual.startTick
          : !!spin ||
            visual.stopTick < visual.startTick ||
            visual.stopTick > state.tick ||
            visual.stopTick > visual.startTick + GAREN_E_DURATION_TICKS ||
            state.tick >= visual.stopTick + GAREN_E_PRESENTATION_TAIL_TICKS)
      )
        throw new Error('Saved match contains invalid Judgment visual state.');
    } else if (spin) throw new Error('Saved Judgment spin is missing its visual state.');
    if (spin) {
      const expectedCompleted = Array.from({ length: spin.strikes }, (_, i) => i + 1).filter(
        (i) => garenEStrikeTick(spin.startTick, spin.strikes, i) <= state.tick
      ).length;
      if (
        champion.champion !== 'garen' ||
        champion.deadAt !== null ||
        state.winner !== null ||
        spin.startTick > state.tick ||
        spin.endTick <= state.tick ||
        spin.endTick !== spin.startTick + GAREN_E_DURATION_TICKS ||
        spin.rank > owner.spellRanks.e ||
        spin.completedStrikes !== expectedCompleted ||
        owner.pendingCast ||
        owner.castAnimation ||
        owner.recallEnd !== null ||
        champion.releaseTick !== null ||
        champion.attackCycle !== null ||
        owner.cooldowns.e > spin.startTick ||
        !Array.from({ length: owner.level }, (_, i) => garenEStrikes(i + 1)).includes(
          spin.strikes
        ) ||
        ![...reachableHaste].some(
          (haste) =>
            spin.cooldownTicks ===
            hastedCooldownTicks(GAREN_E.cooldownSecondsByRank[spin.rank - 1], haste)
        )
      )
        throw new Error('Saved match contains invalid Judgment spin state.');
      const hitIds = new Set<number>();
      for (const hit of spin.hits) {
        const target = champions.find((u) => u.id === hit.targetId);
        if (
          !target ||
          target.team === champion.team ||
          hitIds.has(hit.targetId) ||
          hit.count > spin.completedStrikes ||
          (target.deadAt !== null && target.deadAt < spin.startTick)
        )
          throw new Error('Saved match contains invalid Judgment hit counts.');
        hitIds.add(hit.targetId);
      }
    }
    const justiceVisual = owner.garenRVisual;
    const justicePending =
      champion.champion === 'garen' && owner.pendingCast?.ability === 'r'
        ? owner.pendingCast
        : null;
    if (justiceVisual) {
      const target = unitById.get(justiceVisual.targetId);
      const ended = justiceVisual.releaseTick ?? justiceVisual.stopTick;
      if (
        champion.champion !== 'garen' ||
        !owner.spellRanks.r ||
        justiceVisual.startTick > state.tick ||
        (justiceVisual.killed && justiceVisual.releaseTick === null) ||
        (target && (target.kind !== 'champion' || target.team === champion.team)) ||
        (justiceVisual.releaseTick !== null &&
          (justiceVisual.stopTick !== null ||
            justiceVisual.releaseTick !== justiceVisual.startTick + GAREN_R_WINDUP_TICKS ||
            justiceVisual.releaseTick > state.tick)) ||
        (justiceVisual.stopTick !== null &&
          (justiceVisual.stopTick < justiceVisual.startTick ||
            justiceVisual.stopTick > state.tick ||
            justiceVisual.stopTick > justiceVisual.startTick + GAREN_R_WINDUP_TICKS)) ||
        (ended === null
          ? !justicePending ||
            justicePending.startTick !== justiceVisual.startTick ||
            justicePending.targetId !== justiceVisual.targetId ||
            justicePending.point.x !== justiceVisual.point.x ||
            justicePending.point.y !== justiceVisual.point.y ||
            champion.facing !== justiceVisual.facing
          : !!justicePending || state.tick >= ended + GAREN_R_PRESENTATION_TAIL_TICKS)
      )
        throw new Error('Saved match contains invalid Demacian Justice presentation.');
    } else if (justicePending)
      throw new Error('Saved Demacian Justice cast is missing its presentation.');
    const justiceReveal = owner.garenRReveal;
    if (justiceReveal) {
      const target = champions.find((u) => u.id === justiceReveal.targetId);
      if (
        champion.champion !== 'garen' ||
        !owner.spellRanks.r ||
        !target ||
        target.team === champion.team ||
        !justiceVisual ||
        justiceVisual.startTick !== justiceReveal.startTick ||
        justiceVisual.targetId !== justiceReveal.targetId ||
        justiceReveal.startTick > state.tick ||
        justiceReveal.endTick <= state.tick ||
        justiceReveal.endTick !== justiceReveal.startTick + GAREN_R_REVEAL_TICKS ||
        (target.deadAt !== null && target.deadAt < justiceReveal.startTick)
      )
        throw new Error('Saved match contains invalid Demacian Justice reveal.');
    }
    if (
      (champion.champion !== 'garen' || owner.spellRanks.w === 0) &&
      owner.garenCourageStacks !== 0
    )
      throw new Error('Saved match contains foreign Courage stacks.');
    const courage = owner.garenW;
    if (
      courage &&
      (champion.champion !== 'garen' ||
        champion.deadAt !== null ||
        courage.rank > owner.spellRanks.w ||
        courage.startTick > state.tick ||
        courage.defenseUntil <= state.tick ||
        courage.upfrontUntil !==
          courage.startTick + Math.round(GAREN_W.upfrontSeconds * TICK_RATE) ||
        courage.defenseUntil !==
          courage.startTick + Math.round(GAREN_W.damageReductionSeconds * TICK_RATE))
    )
      throw new Error('Saved match contains invalid Courage state.');
    const courageVisual = owner.garenWVisual;
    if (
      courage &&
      (!courageVisual ||
        courageVisual.startTick !== courage.startTick ||
        courageVisual.stopTick !== null)
    )
      throw new Error('Saved match lacks active Courage presentation.');
    if (courageVisual) {
      const { startTick, stopTick, endReason } = courageVisual;
      const expiry = startTick + Math.round(GAREN_W.damageReductionSeconds * TICK_RATE);
      if (
        champion.champion !== 'garen' ||
        owner.spellRanks.w === 0 ||
        startTick > state.tick ||
        (stopTick === null
          ? endReason !== null ||
            !courage ||
            champion.deadAt !== null ||
            state.winner !== null ||
            state.tick >= expiry
          : endReason === null ||
            stopTick < startTick ||
            stopTick > state.tick ||
            stopTick > expiry ||
            state.tick >= stopTick + GAREN_W_AUDIO_TAIL_TICKS ||
            courage !== null ||
            (champion.deadAt !== null && champion.deadAt < stopTick) ||
            (endReason === 'expired' && stopTick !== expiry) ||
            (endReason === 'death' && (stopTick >= expiry || champion.deadAt !== stopTick)) ||
            (endReason === 'match-end' && (state.winner === null || stopTick !== state.tick)))
      )
        throw new Error('Saved match contains invalid Courage presentation.');
    }
    const garenQ = owner.garenQ;
    if (champion.attackCycle?.leonaEclipse && !owner.spellRanks.w)
      throw new Error('Saved Eclipse attack lacks a learned W.');
    const flare = owner.leonaR;
    if (
      flare &&
      (champion.champion !== 'leona' ||
        state.winner !== null ||
        flare.rank > owner.spellRanks.r ||
        flare.startTick > state.tick ||
        flare.impactTick <= state.tick ||
        flare.releaseTick !== flare.startTick + LEONA_COMBAT_POLICY.solarWindupTicks ||
        flare.impactTick !== flare.startTick + LEONA_COMBAT_POLICY.solarImpactTicks ||
        flare.released !== state.tick >= flare.releaseTick ||
        Math.hypot(flare.point.x - flare.origin.x, flare.point.y - flare.origin.y) >
          LEONA_SPELLS.r.castRange + 1e-6 ||
        (!flare.released &&
          (champion.deadAt !== null ||
            owner.leonaEWindup ||
            champion.releaseTick !== null ||
            champion.attackCycle !== null ||
            owner.recallEnd !== null)) ||
        owner.pendingCast)
    )
      throw new Error('Saved match contains invalid Solar Flare state.');
    const zenith = owner.leonaEWindup;
    if (
      zenith &&
      (champion.champion !== 'leona' ||
        champion.deadAt !== null ||
        state.winner !== null ||
        zenith.rank > owner.spellRanks.e ||
        zenith.startTick > state.tick ||
        zenith.releaseTick <= state.tick ||
        zenith.releaseTick !== zenith.startTick + LEONA_COMBAT_POLICY.zenithWindupTicks ||
        Math.abs(Math.hypot(zenith.direction.x, zenith.direction.y) - 1) > 1e-6 ||
        champion.releaseTick !== null ||
        champion.attackCycle !== null ||
        owner.pendingCast ||
        owner.leonaDash ||
        owner.recallEnd !== null)
    )
      throw new Error('Saved match contains invalid Zenith windup.');
    const dash = owner.leonaDash;
    if (dash) {
      const target = champions.find((u) => u.id === dash.targetId);
      const flightTicks = Math.ceil(
        (LEONA_SPELLS.e.missile.castRange * TICK_RATE) / LEONA_SPELLS.e.missile.speed
      );
      if (
        champion.champion !== 'leona' ||
        champion.deadAt !== null ||
        state.winner !== null ||
        !owner.spellRanks.e ||
        !target ||
        target.team === champion.team ||
        target.deadAt !== null ||
        dash.startTick > state.tick ||
        dash.startTick !==
          dash.castTick + LEONA_COMBAT_POLICY.zenithWindupTicks + flightTicks - 1 ||
        owner.pendingCast ||
        owner.recallEnd !== null ||
        ((champion.releaseTick !== null || champion.attackCycle !== null) &&
          champion.attackCycle?.leonaQRank === undefined)
      )
        throw new Error('Saved match contains invalid Zenith dash.');
    }
    const eclipse = owner.leonaW;
    if (
      eclipse &&
      (champion.champion !== 'leona' ||
        champion.deadAt !== null ||
        state.winner !== null ||
        eclipse.rank > owner.spellRanks.w ||
        eclipse.startTick > state.tick ||
        eclipse.endTick <= state.tick ||
        eclipse.detonationTick !== eclipse.startTick + LEONA_COMBAT_POLICY.eclipseDurationTicks ||
        (eclipse.detonated
          ? eclipse.detonationTick > state.tick ||
            eclipse.endTick !== eclipse.detonationTick + LEONA_COMBAT_POLICY.eclipseDurationTicks
          : eclipse.detonationTick <= state.tick || eclipse.endTick !== eclipse.detonationTick))
    )
      throw new Error('Saved match contains invalid Eclipse state.');
    validateDaybreakVisuals(owner, champion, state);
    validateLeonaAttacks(owner, champion, state);
    validateLeonaDeaths(owner, champion, state.tick);
    validateEclipseVisuals(owner, champion, state);
    validateZenithVisuals(owner, champion, state, unitById);
    validateSolarVisuals(owner, champion, state);
    const daybreak = owner.leonaQ;
    if (
      daybreak &&
      (champion.champion !== 'leona' ||
        champion.deadAt !== null ||
        state.winner !== null ||
        daybreak.rank > owner.spellRanks.q ||
        daybreak.startTick > state.tick ||
        daybreak.endTick !== daybreak.startTick + LEONA_COMBAT_POLICY.attackWindowTicks ||
        daybreak.endTick <= state.tick)
    )
      throw new Error('Saved match contains invalid Daybreak empowerment.');
    const daybreakCycle = champion.attackCycle;
    if (daybreakCycle?.leonaQRank !== undefined) {
      const activation = daybreakCycle.leonaQStartTick!,
        release = daybreakCycle.leonaQReleaseTick!;
      if (
        champion.deadAt !== null ||
        state.winner !== null ||
        daybreakCycle.leonaQRank > owner.spellRanks.q ||
        !owner.leonaQVisuals.some(
          (r) => r.startTick === activation && r.attackStarts.at(-1) === daybreakCycle.startTick
        ) ||
        activation > daybreakCycle.startTick ||
        daybreakCycle.startTick >= activation + LEONA_COMBAT_POLICY.attackWindowTicks ||
        release !== daybreakCycle.startTick + LEONA_COMBAT_POLICY.daybreakWindupTicks ||
        daybreakCycle.endTick !==
          daybreakCycle.startTick + LEONA_COMBAT_POLICY.daybreakCycleTicks ||
        champion.nextAttackTick !== release ||
        (champion.releaseTick === null
          ? release > state.tick
          : champion.releaseTick !== release ||
            release <= state.tick ||
            champion.attackTarget === null ||
            (activation + LEONA_COMBAT_POLICY.attackWindowTicks > state.tick &&
              (!daybreak ||
                daybreak.startTick !== activation ||
                daybreak.rank !== daybreakCycle.leonaQRank)))
      )
        throw new Error('Saved match contains invalid Daybreak captured attack.');
    }
    let previousDeflectTick = -1;
    for (const reaction of owner.garenWDeflects) {
      if (
        champion.champion !== 'garen' ||
        owner.spellRanks.w === 0 ||
        !courageVisual ||
        reaction.tick <= previousDeflectTick ||
        reaction.tick > state.tick ||
        state.tick >= reaction.tick + GAREN_W_DEFLECT_TAIL_TICKS ||
        reaction.castTick > reaction.tick ||
        reaction.tick >=
          reaction.castTick + Math.round(GAREN_W.damageReductionSeconds * TICK_RATE) ||
        (champion.deadAt !== null && reaction.tick > champion.deadAt) ||
        reaction.castTick > courageVisual.startTick ||
        (reaction.castTick < courageVisual.startTick && reaction.tick > courageVisual.startTick) ||
        (reaction.castTick === courageVisual.startTick &&
          courageVisual.stopTick !== null &&
          (courageVisual.endReason === 'expired'
            ? reaction.tick >= courageVisual.stopTick
            : reaction.tick > courageVisual.stopTick))
      )
        throw new Error('Saved match contains invalid Courage deflection history.');
      previousDeflectTick = reaction.tick;
    }
    if (
      ((champion.champion !== 'garen' || champion.deadAt !== null) &&
        owner.garenPassiveReadyTick !== 0) ||
      owner.garenPassiveReadyTick >
        state.tick + Math.round(GAREN_PASSIVE.interruptionSeconds * TICK_RATE)
    )
      throw new Error('Saved match contains invalid Perseverance timing.');
    validatePerseveranceVisual(owner, champion, state.tick, state.winner);
    validateGarenAttacks(owner, champion, state);
    validateMasterYiAttacks(owner, champion, state);
    validatePrimaryTrailRoots(owner, champion, state);
    validatePassiveTrails(owner, champion, state);
    validateHighlanderAudio(owner, champion, state);
    validateHighlanderCasts(owner, champion, state);
    validateHighlanderKills(owner, champion, state);
    validateMeditateDamage(owner, champion, state);
    validateSwordGlows(owner, champion, state);
    validateWujuStyleAudio(owner, champion, state);
    validateMeditateBuffs(owner, champion, state);
    validateMeditateAudio(owner, champion, state);
    validateMeditateCasts(owner, champion, state);
    validateAlphaContacts(owner, champion, state);
    validateAlphaAudio(owner, champion, state);
    validateAlphaCasts(owner, champion, state);
    validateAlphaEnds(owner, champion, state);
    const qCycle = champion.attackCycle;
    if (
      qCycle?.garenQReleaseTick !== undefined &&
      (qCycle.endTick !== champion.nextAttackTick ||
        (champion.releaseTick === null && qCycle.garenQReleaseTick > state.tick))
    )
      throw new Error('Saved Decisive Strike has inconsistent attack deadlines.');
    if (
      qCycle?.garenQReleaseTick !== undefined &&
      !Array.from({ length: owner.level }, (_, index) => garenQAttackTimingAtLevel(index + 1)).some(
        (timing) =>
          qCycle.garenQReleaseTick === qCycle.startTick + timing.windupTicks &&
          qCycle.endTick === qCycle.startTick + timing.periodTicks
      )
    )
      throw new Error('Saved Decisive Strike has invalid captured timing.');
    if (
      champion.attackCycle?.garenQReleaseTick !== undefined &&
      champion.releaseTick !== null &&
      champion.releaseTick !== champion.attackCycle.garenQReleaseTick
    )
      throw new Error('Saved Decisive Strike release disagrees with its animation cycle.');
    if (
      garenQ &&
      (champion.champion !== 'garen' ||
        champion.deadAt !== null ||
        garenQ.rank > owner.spellRanks.q ||
        garenQ.startTick > state.tick ||
        garenQ.attackUntil !==
          garenQ.startTick + Math.round(GAREN_Q.attackWindowSeconds * TICK_RATE) ||
        garenQ.speedUntil !==
          garenQ.startTick +
            Math.round(GAREN_Q.movementSecondsByRank[garenQ.rank - 1] * TICK_RATE) ||
        (garenQ.speedUntil <= state.tick && (garenQ.consumed || garenQ.attackUntil <= state.tick)))
    )
      throw new Error('Saved match contains invalid Decisive Strike state.');
    const qHistory = owner.garenQVisuals,
      latestQ = qHistory.at(-1);
    if (
      garenQ &&
      (!latestQ ||
        latestQ.startTick !== garenQ.startTick ||
        latestQ.rank !== garenQ.rank ||
        (garenQ.consumed
          ? latestQ.endReason !== 'consumed'
          : latestQ.stopTick !== null &&
            !(state.winner !== null && latestQ.endReason === 'match-end')))
    )
      throw new Error('Saved match lacks matching Decisive Strike presentation.');
    let previousQStart = -1;
    for (const [index, r] of qHistory.entries()) {
      const expiry = r.startTick + Math.round(GAREN_Q.attackWindowSeconds * TICK_RATE),
        next = qHistory[index + 1];
      if (
        r.attacks.filter((a) => a.impact !== null).length > 1 ||
        r.attacks.some((a, i) => a.impact !== null && i !== r.attacks.length - 1) ||
        champion.champion !== 'garen' ||
        r.rank > owner.spellRanks.q ||
        r.startTick <= previousQStart ||
        r.startTick > state.tick ||
        (champion.deadAt !== null && r.startTick > champion.deadAt) ||
        (r.stopTick === null
          ? r.endReason !== null ||
            next !== undefined ||
            !garenQ ||
            garenQ.consumed ||
            champion.deadAt !== null ||
            state.winner !== null ||
            state.tick >= expiry
          : r.endReason === null ||
            r.stopTick < r.startTick ||
            r.stopTick > state.tick ||
            r.stopTick > expiry ||
            state.tick >= r.stopTick + GAREN_Q_AUDIO_TAIL_TICKS ||
            (next !== undefined && r.stopTick > next.startTick) ||
            (champion.deadAt !== null && r.stopTick > champion.deadAt) ||
            (r.endReason === 'expired' && r.stopTick !== expiry) ||
            (r.endReason === 'death' && (r.stopTick >= expiry || champion.deadAt !== r.stopTick)) ||
            (r.endReason === 'match-end' && (state.winner === null || r.stopTick !== state.tick)) ||
            (r.endReason === 'recast' && (!next || r.stopTick !== next.startTick)) ||
            (r.endReason === 'consumed' &&
              (r.stopTick >= expiry || r.attacks.at(-1)?.impact?.tick !== r.stopTick)))
      )
        throw new Error('Saved match contains invalid Decisive Strike presentation.');
      let previousAttack = -1;
      for (const a of r.attacks) {
        const landingTick = garenQLandingTick(a),
          landed = state.tick >= landingTick && (a.stopTick === null || a.stopTick > landingTick),
          canLand = state.tick >= landingTick && (a.stopTick === null || a.stopTick >= landingTick),
          recipient = unitById.get(a.targetId),
          silenceTicks = Math.round(GAREN_Q.silenceSeconds * TICK_RATE),
          silenceDurations = [
            silenceTicks,
            Math.max(
              Math.round(0.3 * TICK_RATE),
              Math.round(silenceTicks * (1 - GAREN_W.upfrontTenacity))
            ),
          ];
        const silenceValid = state.riftObjectives
          ? a.silenceEndTick === null ||
            (!!a.impact &&
              a.silenceEndTick >=
                a.impact.tick + Math.min(silenceTicks, Math.round(0.3 * TICK_RATE)) &&
              a.silenceEndTick <= a.impact.tick + silenceTicks)
          : a.silenceEndTick === null
            ? !(
                a.impact &&
                recipient &&
                !isStructureKind(recipient.kind) &&
                recipient.kind !== 'ward' &&
                recipient.monster?.species !== 'baron' &&
                ((recipient.deadAt === null && state.tick < a.impact.tick + silenceTicks) ||
                  (recipient.deadAt !== null && recipient.deadAt > a.impact.tick))
              )
            : !!a.impact &&
              silenceDurations.includes(a.silenceEndTick - a.impact.tick) &&
              !(
                recipient &&
                (isStructureKind(recipient.kind) ||
                  recipient.kind === 'ward' ||
                  recipient.monster?.species === 'baron')
              ) &&
              !(
                recipient?.deadAt === null &&
                a.silenceEndTick > state.tick &&
                recipient.silenceUntil < a.silenceEndTick
              );
        if (
          !silenceValid ||
          (a.landing === null ? landed : !canLand || a.landing.tick !== landingTick) ||
          a.startTick <= previousAttack ||
          a.startTick < r.startTick ||
          a.startTick >= expiry ||
          a.startTick > state.tick ||
          (r.stopTick !== null && a.startTick > r.stopTick) ||
          a.targetId >= state.nextId ||
          a.targetId === champion.id ||
          a.endTick <= a.releaseTick ||
          (a.stopTick === null
            ? a.endReason !== null ||
              a.endTick <= state.tick ||
              champion.deadAt !== null ||
              state.winner !== null ||
              champion.attackCycle?.startTick !== a.startTick
            : a.endReason === null ||
              a.stopTick < a.startTick ||
              a.stopTick > state.tick ||
              a.stopTick > a.endTick ||
              (a.endReason === 'complete' && a.stopTick !== a.endTick) ||
              (a.endReason === 'target-lost' &&
                (a.impact !== null || a.stopTick > a.releaseTick)) ||
              (a.endReason === 'death' && a.stopTick !== champion.deadAt) ||
              (a.endReason === 'match-end' &&
                (state.winner === null || a.stopTick !== state.tick)) ||
              (a.endReason === 'recast' &&
                !qHistory.some((q) => q.startTick === a.stopTick && q.startTick > r.startTick))) ||
          (a.impact === null
            ? state.tick >= a.releaseTick && (a.stopTick === null || a.stopTick > a.releaseTick)
            : a.impact.tick !== a.releaseTick ||
              a.impact.tick > state.tick ||
              (a.stopTick !== null && a.impact.tick > a.stopTick)) ||
          !Array.from({ length: owner.level }, (_, i) => garenQAttackTimingAtLevel(i + 1)).some(
            (timing) =>
              a.releaseTick === a.startTick + timing.windupTicks &&
              a.endTick === a.startTick + timing.periodTicks
          )
        )
          throw new Error('Saved match contains invalid Decisive Strike attack presentation.');
        previousAttack = a.startTick;
      }
      previousQStart = r.startTick;
    }
    if (
      qCycle?.garenQRank !== undefined &&
      state.tick < qCycle.endTick &&
      !qHistory.some(
        (r) =>
          r.rank === qCycle.garenQRank &&
          r.attacks.some(
            (a) =>
              a.startTick === qCycle.startTick &&
              a.releaseTick === qCycle.garenQReleaseTick &&
              a.endTick === qCycle.endTick &&
              (a.stopTick === null || (a.endReason === 'action' && a.impact !== null)) &&
              (champion.releaseTick === null || a.targetId === champion.attackTarget)
          )
      )
    )
      throw new Error('Saved match lacks captured Decisive Strike attack presentation.');
    if (
      champion.attackCycle?.garenQRank !== undefined &&
      champion.attackCycle.garenQRank > owner.spellRanks.q
    )
      throw new Error('Saved Decisive Strike has an unavailable rank.');
    const cast = owner.pendingCast;
    if (cast) {
      if (champion.champion === 'ahri' && cast.ability === 'r')
        throw new Error('Spirit Rush has no pending windup.');
      const garenR = champion.champion === 'garen' && cast.ability === 'r';
      const ahriQ = champion.champion === 'ahri' && cast.ability === 'q';
      const ahriW = champion.champion === 'ahri' && cast.ability === 'w';
      const ahriE = champion.champion === 'ahri' && cast.ability === 'e';
      const luxR = champion.champion === 'lux' && cast.ability === 'r';
      const luxW = champion.champion === 'lux' && cast.ability === 'w';
      const luxE = champion.champion === 'lux' && cast.ability === 'e';
      const seconds = ahriE
        ? AHRI_E.castSeconds
        : ahriW
          ? AHRI_W_POLICY.windupTicks / TICK_RATE
          : ahriQ
            ? AHRI_Q.castSeconds
            : garenR
              ? GAREN_R_WINDUP_TICKS / TICK_RATE
              : luxR
                ? LUX_R.castSeconds
                : luxW
                  ? LUX_W.castSeconds
                  : luxE
                    ? LUX_E.castSeconds
                    : cast.ability === 'q'
                      ? LUX_BINDING.castSeconds
                      : ASHE_CASTS[cast.ability].castSeconds;
      if (
        cast.releaseTick !== cast.startTick + seconds * TICK_RATE ||
        (ahriE && cast.damage < AHRI_E.damageByRank[cast.rank - 1]) ||
        (ahriQ && cast.damage < AHRI_Q.namedDamageByRank[cast.rank - 1]) ||
        (ahriW &&
          (cast.damage < AHRI_W.damageByRank[cast.rank - 1] ||
            !state.ahriFoxFires.some(
              (fire) =>
                fire.sourceId === champion.id &&
                fire.startTick === cast.startTick &&
                fire.damage === cast.damage &&
                fire.rank === cast.rank &&
                fire.releaseTick === cast.releaseTick
            ))) ||
        luxR !== (cast.origin !== undefined) ||
        luxW !== (cast.shield !== undefined) ||
        luxE !== (cast.detonateRequested !== undefined) ||
        garenR !== (cast.targetId !== undefined) ||
        (garenR &&
          (cast.damage !== 0 ||
            !justiceReveal ||
            justiceReveal.targetId !== cast.targetId ||
            justiceReveal.startTick !== cast.startTick ||
            champion.releaseTick !== null ||
            champion.attackCycle !== null)) ||
        (luxW && cast.damage !== 0) ||
        (cast.origin &&
          Math.abs(
            Math.hypot(cast.point.x - cast.origin.x, cast.point.y - cast.origin.y) - LUX_R.range
          ) > 1e-6)
      )
        throw new Error('Saved match contains invalid champion cast geometry or timing.');
    }
    if (
      cast &&
      (champion.champion === 'leona' ||
        !compatibleCast(cast.ability) ||
        cast.rank > owner.spellRanks[cast.ability] ||
        cast.startTick > state.tick ||
        cast.releaseTick <= state.tick ||
        champion.deadAt !== null ||
        state.winner !== null ||
        owner.recallEnd !== null)
    )
      throw new Error('Saved match contains an invalid pending cast.');
    const animation = owner.castAnimation;
    const leonaCast =
      owner.leonaEWindup ?? (owner.leonaR && !owner.leonaR.released ? owner.leonaR : null);
    if (
      leonaCast &&
      (!animation ||
        animation.startTick !== leonaCast.startTick ||
        animation.ability !== (owner.leonaEWindup ? 'e' : 'r'))
    )
      throw new Error('Saved Leona windup lacks its cast presentation.');
    if (
      (animation &&
        (!compatibleCast(animation.ability) ||
          animation.startTick > state.tick ||
          champion.deadAt !== null ||
          state.winner !== null ||
          owner.recallEnd !== null)) ||
      (cast &&
        (!animation ||
          animation.ability !== cast.ability ||
          animation.startTick !== cast.startTick))
    )
      throw new Error('Saved match contains an invalid cast animation.');
  }
  for (const area of state.visionAreas) {
    if (area.sourceId === undefined) continue;
    const source = championById.get(area.sourceId);
    if (area.kind !== 'scout' || !source || source.team !== area.team)
      throw new Error('Saved match contains invalid scout ownership.');
  }
  for (const command of state.commands) {
    if (command.type !== 'cast' || command.targetId === undefined) continue;
    const source = championById.get(command.unit);
    const owner = owners.find((s) => s.id === command.unit);
    if (
      !(source?.champion === 'garen' && command.ability === 'r') &&
      !(source?.champion === 'masteryi' && command.ability === 'q') &&
      !(source?.champion === 'darius' && command.ability === 'r') &&
      !(source?.champion === 'vi' && command.ability === 'r') &&
      !(source?.champion === 'morgana' && command.ability === 'e') &&
      !(owner && isSummonerSlot(command.ability) && owner.summoners[command.ability] === 'smite')
    )
      throw new Error('Saved match contains incompatible targeted cast data.');
  }
  return state;
}

function isArrayIndexKey(key: string): boolean {
  const len = key.length;
  if (len === 0 || len > 10) return false;
  const c0 = key.charCodeAt(0);
  if (c0 < 48 || c0 > 57) return false;
  if (c0 === 48) return len === 1;
  for (let i = 1; i < len; i++) {
    const c = key.charCodeAt(i);
    if (c < 48 || c > 57) return false;
  }
  const n = Number(key);
  return n < 0xffffffff;
}

const ENCODED_KEY_PREFIX_CACHE = new Map<string, string>();
const ENCODED_STR_CACHE = new Map<string, string>();
interface KeyShapeEntry {
  orig: string[];
  sorted: string[];
  prefixes: string[];
  fastTag: number;
}
const KEY_SHAPE_CACHE = new Map<string, KeyShapeEntry[]>();

function encodeString(s: string): string {
  const len = s.length;
  if (len <= 32) {
    const cached = ENCODED_STR_CACHE.get(s);
    if (cached !== undefined) return cached;
  }
  let res: string | undefined;
  for (let i = 0; i < len; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x20 || c === 0x22 || c === 0x5c || c >= 0xd800) {
      res = JSON.stringify(s);
      break;
    }
  }
  if (res === undefined) res = `"${s}"`;
  if (len <= 32 && ENCODED_STR_CACHE.size < 1024) ENCODED_STR_CACHE.set(s, res);
  return res;
}

function encodeKeyPrefix(k: string): string {
  let prefix = ENCODED_KEY_PREFIX_CACHE.get(k);
  if (prefix !== undefined) return prefix;
  prefix = encodeString(k) + ':';
  if (ENCODED_KEY_PREFIX_CACHE.size < 4096) ENCODED_KEY_PREFIX_CACHE.set(k, prefix);
  return prefix;
}

function classifyFastShape(sorted: string[]): number {
  const len = sorted.length;
  if (
    len === 5 &&
    sorted[0] === 'audience' &&
    sorted[1] === 'facing' &&
    sorted[2] === 'tick' &&
    sorted[3] === 'x' &&
    sorted[4] === 'y'
  ) {
    return 1; // ZenithPointFrame
  }
  if (
    len === 6 &&
    sorted[0] === 'audience' &&
    sorted[1] === 'facing' &&
    sorted[2] === 'pose' &&
    sorted[3] === 'tick' &&
    sorted[4] === 'x' &&
    sorted[5] === 'y'
  ) {
    return 2; // ZenithPoseFrame / DaybreakFrame
  }
  if (
    len === 6 &&
    sorted[0] === 'audience' &&
    sorted[1] === 'facing' &&
    sorted[2] === 'sourcePoint' &&
    sorted[3] === 'tick' &&
    sorted[4] === 'x' &&
    sorted[5] === 'y'
  ) {
    return 3; // AhriQProjFrame
  }
  if (
    len === 3 &&
    sorted[0] === 'primary' &&
    sorted[1] === 'tick' &&
    sorted[2] === 'transition'
  ) {
    return 4; // AnimationTimeline
  }
  if (
    len === 8 &&
    sorted[0] === 'clip' &&
    sorted[1] === 'cut' &&
    sorted[2] === 'kind' &&
    sorted[3] === 'loop' &&
    sorted[4] === 'rate' &&
    sorted[5] === 'settled' &&
    sorted[6] === 'time' &&
    sorted[7] === 'unclampedTime'
  ) {
    return 5; // PrimaryPose
  }
  if (
    len === 3 &&
    sorted[0] === 'current' &&
    sorted[1] === 'previous' &&
    sorted[2] === 'startTick'
  ) {
    return 6; // RunClock / IdleClock
  }
  if (
    len === 5 &&
    sorted[0] === 'kind' &&
    sorted[1] === 'lane' &&
    sorted[2] === 'offset' &&
    sorted[3] === 'team' &&
    sorted[4] === 'tick'
  ) {
    return 7; // PendingSpawn
  }
  return 0;
}

function resolveObjectKeyShape(keys: string[]): KeyShapeEntry {
  const len = keys.length;
  const k0 = keys[0];
  const kLast = keys[len - 1];
  const kMid = keys[len >> 1];
  let bucket = KEY_SHAPE_CACHE.get(k0);
  if (bucket !== undefined) {
    for (let b = 0; b < bucket.length; b++) {
      const entry = bucket[b];
      const orig = entry.orig;
      if (orig.length !== len || orig[len - 1] !== kLast || orig[len >> 1] !== kMid) continue;
      let match = true;
      for (let i = 1; i < len - 1; i++) {
        if (orig[i] !== keys[i]) {
          match = false;
          break;
        }
      }
      if (match) return entry;
    }
  }
  let isSorted = true;
  for (let i = 1; i < len; i++) {
    if (keys[i - 1] > keys[i]) {
      isSorted = false;
      break;
    }
  }
  const orig = keys.slice();
  const sorted = isSorted ? orig : keys.sort();
  const prefixes = new Array<string>(len);
  for (let i = 0; i < len; i++) prefixes[i] = encodeKeyPrefix(sorted[i]);
  const entry: KeyShapeEntry = { orig, sorted, prefixes, fastTag: classifyFastShape(sorted) };
  if (bucket === undefined) {
    if (KEY_SHAPE_CACHE.size < 512) KEY_SHAPE_CACHE.set(k0, [entry]);
  } else if (bucket.length < 16) {
    bucket.push(entry);
  }
  return entry;
}

function encodeFastAudience(v: unknown): string | null {
  if (!Array.isArray(v)) return null;
  const len = v.length;
  if (len === 0) return '[]';
  if (len === 1) {
    const a0 = v[0];
    if (a0 === 'blue') return '["blue"]';
    if (a0 === 'red') return '["red"]';
    return null;
  }
  if (len === 2) {
    const a0 = v[0];
    const a1 = v[1];
    if (a0 === 'blue' && a1 === 'red') return '["blue","red"]';
    if (a0 === 'red' && a1 === 'blue') return '["red","blue"]';
  }
  return null;
}

let encodeBuf = '';

function appendCanonicalObject(obj: Record<string, unknown>): void {
  const keys = Object.keys(obj);
  const len = keys.length;
  if (len === 0) {
    encodeBuf += '{}';
    return;
  }
  // Monomorphic fast-paths for ultra-frequent 1-key and 2-key snapshot objects.
  if (len === 1 && keys[0] === 'type') {
    const tv = obj.type;
    if (typeof tv === 'string') {
      encodeBuf += `{"type":${encodeString(tv)}}`;
      return;
    }
  }
  if (len === 2) {
    const k0 = keys[0];
    const k1 = keys[1];
    if (k0 === 'x' && k1 === 'y') {
      const x = obj.x;
      const y = obj.y;
      if (typeof x === 'number' && typeof y === 'number' && Number.isFinite(x) && Number.isFinite(y)) {
        encodeBuf += `{"x":${x},"y":${y}}`;
        return;
      }
    } else if (k0 === 'blue' && k1 === 'red') {
      const bv = obj.blue;
      const rv = obj.red;
      if (
        (bv === null || (typeof bv === 'number' && Number.isFinite(bv))) &&
        (rv === null || (typeof rv === 'number' && Number.isFinite(rv)))
      ) {
        encodeBuf += `{"blue":${bv},"red":${rv}}`;
        return;
      }
    } else if ((k0 === 'type' && k1 === 'point') || (k0 === 'point' && k1 === 'type')) {
      const tv = obj.type;
      const pv = obj.point;
      if (
        typeof tv === 'string' &&
        pv !== null &&
        typeof pv === 'object' &&
        !Array.isArray(pv) &&
        typeof (pv as { toJSON?: unknown }).toJSON !== 'function'
      ) {
        encodeBuf += '{"point":';
        appendCanonicalObject(pv as Record<string, unknown>);
        encodeBuf += `,"type":${encodeString(tv)}}`;
        return;
      }
    }
  }
  // Match Object.fromEntries(Object.entries(obj).sort(...)) key order:
  // array-index keys stay first in ascending numeric order (as Object.keys returns them),
  // followed by remaining string keys in UTF-16 code unit order.
  const c0 = keys[0].charCodeAt(0);
  let sorted: string[];
  let prefixes: string[] | null = null;
  if (c0 < 48 || c0 > 57) {
    if (len === 1) {
      sorted = keys;
    } else if (len === 2) {
      if (keys[0] > keys[1]) {
        const tmp = keys[0];
        keys[0] = keys[1];
        keys[1] = tmp;
      }
      sorted = keys;
    } else {
      const shape = resolveObjectKeyShape(keys);
      const tag = shape.fastTag;
      if (tag === 1) {
        const aud = encodeFastAudience(obj.audience);
        const facing = obj.facing;
        const tickV = obj.tick;
        const x = obj.x;
        const y = obj.y;
        if (
          aud !== null &&
          typeof facing === 'number' &&
          Number.isFinite(facing) &&
          typeof tickV === 'number' &&
          Number.isFinite(tickV) &&
          typeof x === 'number' &&
          Number.isFinite(x) &&
          typeof y === 'number' &&
          Number.isFinite(y)
        ) {
          encodeBuf += `{"audience":${aud},"facing":${facing},"tick":${tickV},"x":${x},"y":${y}}`;
          return;
        }
      } else if (tag === 2) {
        const aud = encodeFastAudience(obj.audience);
        const facing = obj.facing;
        const pose = obj.pose;
        const tickV = obj.tick;
        const x = obj.x;
        const y = obj.y;
        if (
          aud !== null &&
          typeof facing === 'number' &&
          Number.isFinite(facing) &&
          (pose === null || (typeof pose === 'object' && !Array.isArray(pose) && typeof (pose as { toJSON?: unknown }).toJSON !== 'function')) &&
          typeof tickV === 'number' &&
          Number.isFinite(tickV) &&
          typeof x === 'number' &&
          Number.isFinite(x) &&
          typeof y === 'number' &&
          Number.isFinite(y)
        ) {
          if (pose === null) {
            encodeBuf += `{"audience":${aud},"facing":${facing},"pose":null,"tick":${tickV},"x":${x},"y":${y}}`;
          } else {
            encodeBuf += `{"audience":${aud},"facing":${facing},"pose":`;
            appendCanonicalObject(pose as Record<string, unknown>);
            encodeBuf += `,"tick":${tickV},"x":${x},"y":${y}}`;
          }
          return;
        }
      } else if (tag === 3) {
        const aud = encodeFastAudience(obj.audience);
        const facing = obj.facing;
        const sp = obj.sourcePoint as Record<string, unknown> | null;
        const tickV = obj.tick;
        const x = obj.x;
        const y = obj.y;
        if (
          aud !== null &&
          typeof facing === 'number' &&
          Number.isFinite(facing) &&
          sp !== null &&
          typeof sp === 'object' &&
          !Array.isArray(sp) &&
          typeof (sp as { toJSON?: unknown }).toJSON !== 'function' &&
          typeof tickV === 'number' &&
          Number.isFinite(tickV) &&
          typeof x === 'number' &&
          Number.isFinite(x) &&
          typeof y === 'number' &&
          Number.isFinite(y)
        ) {
          encodeBuf += `{"audience":${aud},"facing":${facing},"sourcePoint":`;
          appendCanonicalObject(sp);
          encodeBuf += `,"tick":${tickV},"x":${x},"y":${y}}`;
          return;
        }
      } else if (tag === 4) {
        const primary = obj.primary;
        const tickV = obj.tick;
        const tr = obj.transition;
        if (
          primary !== null &&
          typeof primary === 'object' &&
          !Array.isArray(primary) &&
          typeof (primary as { toJSON?: unknown }).toJSON !== 'function' &&
          typeof tickV === 'number' &&
          Number.isFinite(tickV) &&
          (tr === null ||
            (typeof tr === 'object' &&
              !Array.isArray(tr) &&
              typeof (tr as { toJSON?: unknown }).toJSON !== 'function'))
        ) {
          encodeBuf += '{"primary":';
          appendCanonicalObject(primary as Record<string, unknown>);
          if (tr === null) {
            encodeBuf += `,"tick":${tickV},"transition":null}`;
          } else {
            encodeBuf += `,"tick":${tickV},"transition":`;
            appendCanonicalObject(tr as Record<string, unknown>);
            encodeBuf += '}';
          }
          return;
        }
      } else if (tag === 5) {
        const clip = obj.clip;
        const cut = obj.cut;
        const kind = obj.kind;
        const loop = obj.loop;
        const rate = obj.rate;
        const settled = obj.settled;
        const time = obj.time;
        const unclampedTime = obj.unclampedTime;
        if (
          typeof clip === 'string' &&
          typeof cut === 'boolean' &&
          typeof kind === 'string' &&
          typeof loop === 'boolean' &&
          typeof rate === 'number' &&
          Number.isFinite(rate) &&
          typeof settled === 'boolean' &&
          typeof time === 'number' &&
          Number.isFinite(time) &&
          typeof unclampedTime === 'number' &&
          Number.isFinite(unclampedTime)
        ) {
          encodeBuf += `{"clip":${encodeString(clip)},"cut":${cut},"kind":${encodeString(kind)},"loop":${loop},"rate":${rate},"settled":${settled},"time":${time},"unclampedTime":${unclampedTime}}`;
          return;
        }
      } else if (tag === 6) {
        const cur = obj.current;
        const prev = obj.previous;
        const st = obj.startTick;
        if (
          typeof cur === 'number' &&
          Number.isFinite(cur) &&
          typeof prev === 'number' &&
          Number.isFinite(prev) &&
          typeof st === 'number' &&
          Number.isFinite(st)
        ) {
          encodeBuf += `{"current":${cur},"previous":${prev},"startTick":${st}}`;
          return;
        }
      } else if (tag === 7) {
        const kind = obj.kind;
        const lane = obj.lane;
        const offset = obj.offset;
        const team = obj.team;
        const tickV = obj.tick;
        if (
          typeof kind === 'string' &&
          typeof lane === 'number' &&
          Number.isFinite(lane) &&
          typeof offset === 'number' &&
          Number.isFinite(offset) &&
          typeof team === 'string' &&
          typeof tickV === 'number' &&
          Number.isFinite(tickV)
        ) {
          encodeBuf += `{"kind":${encodeString(kind)},"lane":${lane},"offset":${offset},"team":${encodeString(team)},"tick":${tickV}}`;
          return;
        }
      }
      sorted = shape.sorted;
      prefixes = shape.prefixes;
    }
  } else {
    let split = 0;
    while (split < len && isArrayIndexKey(keys[split])) split++;
    const tailLen = len - split;
    if (tailLen === 2) {
      if (keys[split] > keys[split + 1]) {
        const tmp = keys[split];
        keys[split] = keys[split + 1];
        keys[split + 1] = tmp;
      }
    } else if (tailLen > 2 && tailLen <= 16) {
      for (let i = split + 1; i < len; i++) {
        const cur = keys[i];
        let j = i - 1;
        while (j >= split && keys[j] > cur) {
          keys[j + 1] = keys[j];
          j--;
        }
        keys[j + 1] = cur;
      }
    } else if (tailLen > 16) {
      if (split === 0) {
        keys.sort();
      } else {
        const tail = keys.slice(split).sort();
        for (let i = 0; i < tailLen; i++) keys[split + i] = tail[i];
      }
    }
    sorted = keys;
  }
  encodeBuf += '{';
  let first = true;
  for (let i = 0; i < len; i++) {
    const k = sorted[i];
    let v = obj[k];
    if (v === null) {
      if (!first) encodeBuf += ',';
      else first = false;
      encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
      encodeBuf += 'null';
    } else {
      let vt = typeof v;
      if (vt === 'object') {
        const withToJson = v as { toJSON?: (k: string) => unknown };
        if (typeof withToJson.toJSON === 'function') {
          v = withToJson.toJSON(k);
          if (v === null) {
            if (!first) encodeBuf += ',';
            else first = false;
            encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
            encodeBuf += 'null';
            continue;
          }
          vt = typeof v;
        }
      }
      if (vt === 'number') {
        if (Number.isFinite(v as number)) {
          if (!first) encodeBuf += ',';
          else first = false;
          encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
          encodeBuf += v as number;
        } else if (v === Infinity) {
          if (!first) encodeBuf += ',';
          else first = false;
          encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
          encodeBuf += '"Infinity"';
        } else {
          throw new Error('Cannot save invalid numeric state.');
        }
      } else if (vt === 'string') {
        if (!first) encodeBuf += ',';
        else first = false;
        encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
        encodeBuf += encodeString(v as string);
      } else if (vt === 'boolean') {
        if (!first) encodeBuf += ',';
        else first = false;
        encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
        encodeBuf += v ? 'true' : 'false';
      } else if (vt === 'object') {
        if (!first) encodeBuf += ',';
        else first = false;
        encodeBuf += prefixes !== null ? prefixes[i] : encodeKeyPrefix(k);
        if (Array.isArray(v)) appendCanonicalArray(v);
        else appendCanonicalObject(v as Record<string, unknown>);
      }
    }
  }
  encodeBuf += '}';
}

function appendCanonicalArray(arr: unknown[]): void {
  const len = arr.length;
  if (len === 0) {
    encodeBuf += '[]';
    return;
  }
  if (len <= 2) {
    const fast = encodeFastAudience(arr);
    if (fast !== null) {
      encodeBuf += fast;
      return;
    }
  }
  encodeBuf += '[';
  for (let i = 0; i < len; i++) {
    if (i > 0) encodeBuf += ',';
    let item = arr[i];
    if (item === null) {
      encodeBuf += 'null';
    } else {
      let it = typeof item;
      if (it === 'object') {
        const withToJson = item as { toJSON?: (k: string) => unknown };
        if (typeof withToJson.toJSON === 'function') {
          item = withToJson.toJSON(String(i));
          if (item === null) {
            encodeBuf += 'null';
            continue;
          }
          it = typeof item;
        }
      }
      if (it === 'number') {
        if (Number.isFinite(item as number)) encodeBuf += item as number;
        else if (item === Infinity) encodeBuf += '"Infinity"';
        else throw new Error('Cannot save invalid numeric state.');
      } else if (it === 'string') {
        encodeBuf += encodeString(item as string);
      } else if (it === 'boolean') {
        encodeBuf += item ? 'true' : 'false';
      } else if (it === 'object') {
        if (Array.isArray(item)) appendCanonicalArray(item);
        else appendCanonicalObject(item as Record<string, unknown>);
      } else {
        encodeBuf += 'null';
      }
    }
  }
  encodeBuf += ']';
}

function encodeCanonical(value: unknown, key: string): string | undefined {
  if (value !== null && typeof value === 'object') {
    const withToJson = value as { toJSON?: (k: string) => unknown };
    if (typeof withToJson.toJSON === 'function') value = withToJson.toJSON(key);
  }
  if (value === null) return 'null';
  const t = typeof value;
  if (t === 'number') {
    if (Number.isFinite(value as number)) return String(value);
    if (value === Infinity) return '"Infinity"';
    throw new Error('Cannot save invalid numeric state.');
  }
  if (t === 'string') return encodeString(value as string);
  if (t === 'boolean') return value ? 'true' : 'false';
  if (t !== 'object') return undefined;
  const prev = encodeBuf;
  encodeBuf = '';
  try {
    if (Array.isArray(value)) appendCanonicalArray(value);
    else appendCanonicalObject(value as Record<string, unknown>);
    return encodeBuf;
  } finally {
    encodeBuf = prev;
  }
}

/** Infinity is an explicit disabled deadline, never JSON's ambiguous null. */
export function encodeSnapshot(value: unknown): string {
  const result = encodeCanonical(value, '');
  return result === undefined ? (JSON.stringify(value) as string) : result;
}
