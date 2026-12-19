// All six hit emitters have their only birth on the local first-update tick
// (derived from leona-sunlight-particles.json without pulling render tables into the entry chunk).
// Type-0 linger caps do not extend these authored natural particle lives.
export const SUNLIGHT_VISUAL_HISTORY_TICKS = 65;
// Explicit local attachment until native script dispatch is measured.
export const SUNLIGHT_BONE = 'C_BUFFBONE_GLB_CENTER_LOC';
