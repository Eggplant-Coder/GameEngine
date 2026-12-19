export interface Vec2 {
  x: number;
  y: number;
}
export const distance = (a: Vec2, b: Vec2) => Math.hypot(a.x - b.x, a.y - b.y);
export function distanceLeqXY(ax: number, ay: number, bx: number, by: number, r: number): boolean {
  if (r < 0) return false;
  const dx = ax - bx;
  if (dx > r || dx < -r) return false;
  const dy = ay - by;
  if (dy > r || dy < -r) return false;
  const sq = dx * dx + dy * dy;
  const r2 = r * r;
  if (sq > r2 * 1.000001) return false;
  if (sq < r2 * 0.999999) return true;
  return Math.hypot(dx, dy) <= r;
}
export function distanceLeq(a: Vec2, b: Vec2, r: number): boolean {
  return distanceLeqXY(a.x, a.y, b.x, b.y, r);
}
export function distanceLt(a: Vec2, b: Vec2, r: number): boolean {
  if (r <= 0) return false;
  const dx = a.x - b.x;
  if (dx >= r || dx <= -r) return false;
  const dy = a.y - b.y;
  if (dy >= r || dy <= -r) return false;
  const sq = dx * dx + dy * dy;
  const r2 = r * r;
  if (sq > r2 * 1.000001) return false;
  if (sq < r2 * 0.999999) return true;
  return Math.hypot(dx, dy) < r;
}
export function distanceGt(a: Vec2, b: Vec2, r: number): boolean {
  return !distanceLeqXY(a.x, a.y, b.x, b.y, r);
}
export const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export function direction(a: Vec2, b: Vec2): Vec2 {
  const d = distance(a, b);
  return d > 0.0001 ? { x: (b.x - a.x) / d, y: (b.y - a.y) / d } : { x: 0, y: 0 };
}
export function segmentDistance(p: Vec2, a: Vec2, b: Vec2): number {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const t = clamp(((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy || 1), 0, 1);
  return Math.hypot(p.x - (a.x + dx * t), p.y - (a.y + dy * t));
}
/** First contact along a swept circle, including an initial overlap. */
export function sweepCircleXY(
  ax: number,
  ay: number,
  bx: number,
  by: number,
  cx: number,
  cy: number,
  radius: number
): number | null {
  const dx = bx - ax,
    dy = by - ay,
    fx = ax - cx,
    fy = ay - cy;
  const cc = fx * fx + fy * fy - radius * radius;
  if (cc <= 0) return 0;
  const aa = dx * dx + dy * dy;
  if (aa === 0) return null;
  const bb = 2 * (fx * dx + fy * dy),
    disc = bb * bb - 4 * aa * cc;
  if (disc < 0) return null;
  const t = (-bb - Math.sqrt(disc)) / (2 * aa);
  return t >= 0 && t <= 1 ? t : null;
}
export function sweepCircle(a: Vec2, b: Vec2, c: Vec2, radius: number): number | null {
  return sweepCircleXY(a.x, a.y, b.x, b.y, c.x, c.y, radius);
}
export class Random {
  constructor(public state: number) {
    this.state >>>= 0;
  }
  next(): number {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t = this.state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  between(a: number, b: number): number {
    return a + (b - a) * this.next();
  }
}
