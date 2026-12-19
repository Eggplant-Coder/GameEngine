/** Source lifetime plus one interpolation endpoint (derived from lux-e-particles.json
 * without pulling the full particle profile table into the entry chunk). Native callback
 * anchor and stop/linger need comparison; the authored 10-second linger is not a new tail. */
export const LUX_E_HIT_SECONDS = 0.30000001192092896;
export const LUX_E_HIT_HISTORY_TICKS = Math.ceil(LUX_E_HIT_SECONDS * 60) + 1;
