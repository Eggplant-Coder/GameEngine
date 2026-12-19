import { clamp, distance, lerp, segmentDistance, type Vec2 } from './math';
import type { Team } from './types';
import type { TerrainQueries, NavigationCircle } from './battlefield';

export interface NavGridMetadata {
  width: number;
  height: number;
  cellSize: number;
  minimum: number[];
  heightWidth: number;
  heightHeight: number;
  heightSpacing: number[];
  sections: { flags: number[]; heights: number[] };
}

const BRUSH = 1,
  WALL = 2,
  STRUCTURE = 4,
  TRANSPARENT = 64;
const BLUE_GATE = 1024,
  RED_GATE = 2048,
  NEUTRAL_VISION = 4096;
const HALF = 7425;

/** Source X/Z to centered simulation X/Y. Heights remain in source game units. */
export const fromRiot = (x: number, z: number): Vec2 => ({ x: x - HALF, y: HALF - z });
export const toRiot = (point: Vec2): Vec2 => ({ x: point.x + HALF, y: HALF - point.y });

/** Exact squared distance between a segment and an axis-aligned cell rectangle. */
function segmentBoxDistance(
  ax: number,
  ay: number,
  bx: number,
  by: number,
  x: number,
  y: number,
  size: number
): number {
  const dx = bx - ax,
    dy = by - ay;
  const xMax = x + size,
    yMax = y + size;
  let lo = 0,
    hi = 1;
  if (dx === 0) {
    if (ax < x || ax > xMax) lo = 2;
  } else {
    const t1 = (x - ax) / dx,
      t2 = (xMax - ax) / dx;
    lo = Math.max(lo, Math.min(t1, t2));
    hi = Math.min(hi, Math.max(t1, t2));
  }
  if (lo !== 2) {
    if (dy === 0) {
      if (ay < y || ay > yMax) lo = 2;
    } else {
      const t1 = (y - ay) / dy,
        t2 = (yMax - ay) / dy;
      lo = Math.max(lo, Math.min(t1, t2));
      hi = Math.min(hi, Math.max(t1, t2));
    }
  }
  if (lo <= hi) return 0;
  const acx = ax < x ? x : ax > xMax ? xMax : ax;
  const acy = ay < y ? y : ay > yMax ? yMax : ay;
  const bcx = bx < x ? x : bx > xMax ? xMax : bx;
  const bcy = by < y ? y : by > yMax ? yMax : by;
  const da = (ax - acx) ** 2 + (ay - acy) ** 2;
  const db = (bx - bcx) ** 2 + (by - bcy) ** 2;
  let best = da < db ? da : db;
  const length = dx * dx + dy * dy;
  let t = length ? clamp(((x - ax) * dx + (y - ay) * dy) / length, 0, 1) : 0;
  let d = (x - ax - dx * t) ** 2 + (y - ay - dy * t) ** 2;
  if (d < best) best = d;
  t = length ? clamp(((xMax - ax) * dx + (y - ay) * dy) / length, 0, 1) : 0;
  d = (xMax - ax - dx * t) ** 2 + (y - ay - dy * t) ** 2;
  if (d < best) best = d;
  t = length ? clamp(((x - ax) * dx + (yMax - ay) * dy) / length, 0, 1) : 0;
  d = (x - ax - dx * t) ** 2 + (yMax - ay - dy * t) ** 2;
  if (d < best) best = d;
  t = length ? clamp(((xMax - ax) * dx + (yMax - ay) * dy) / length, 0, 1) : 0;
  d = (xMax - ax - dx * t) ** 2 + (yMax - ay - dy * t) ** 2;
  if (d < best) best = d;
  return best;
}

const IS_LITTLE_ENDIAN = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;

export class NavGrid implements TerrainQueries {
  readonly flags: Uint16Array;
  readonly heightRange: [number, number] = [Infinity, -Infinity];
  private readonly width: number;
  private readonly height: number;
  private readonly cellSize: number;
  private readonly minX: number;
  private readonly minZ: number;
  private readonly cellX: Float64Array;
  private readonly cellY: Float64Array;
  private heights: Float32Array;
  private brush: Int32Array;
  private gates: Int32Array;
  private losSpecial: Uint8Array;
  private losClear: Uint8Array | null = null;
  private clearBlue: Uint8Array | null = null;
  private clearRed: Uint8Array | null = null;
  private passability = new Map<string, Uint8Array>();
  private edgePassability = new Map<string, Uint16Array>();
  private costs: Float64Array;
  private parents: Int32Array;
  private stamps: Uint32Array;
  private heapPos: Int32Array;
  private generation = 0;
  private heapIndex = new Int32Array(256);
  private heapScore = new Float64Array(256);
  private rawPathBuf = new Int32Array(256);
  // Direct-mapped exact-coordinate LoS cache for rays that miss the O(1) clearance fast path.
  private readonly losCacheAX = new Float64Array(2048);
  private readonly losCacheAY = new Float64Array(2048);
  private readonly losCacheBX = new Float64Array(2048);
  private readonly losCacheBY = new Float64Array(2048);
  private readonly losCacheRes = new Uint8Array(2048);
  // Direct-mapped raw A* cell-path cache for reachable !hasAvoid searches (exact smoothing still runs from startX, startY).
  private readonly pathCacheSi = new Int32Array(512).fill(-1);
  private readonly pathCacheEi = new Int32Array(512);
  private readonly pathCacheEndX = new Float64Array(512);
  private readonly pathCacheEndY = new Float64Array(512);
  private readonly pathCacheRadius = new Float64Array(512);
  private readonly pathCacheTeam = new Uint8Array(512);
  private readonly pathCacheCells: (Int32Array | null)[] = new Array(512).fill(null);

  constructor(
    readonly metadata: NavGridMetadata,
    bytes: ArrayBuffer
  ) {
    const m = metadata,
      count = m.width * m.height;
    if (
      !Number.isInteger(count) ||
      count <= 0 ||
      count > 4_000_000 ||
      m.cellSize <= 0 ||
      m.heightSpacing.some((x) => !Number.isFinite(x) || x <= 0)
    )
      throw new Error('Invalid navigation dimensions');
    this.width = m.width;
    this.height = m.height;
    this.cellSize = m.cellSize;
    this.minX = m.minimum[0];
    this.minZ = m.minimum[2];
    const cellX = new Float64Array(m.width);
    for (let x = 0; x < m.width; x++) cellX[x] = this.minX + (x + 0.5) * m.cellSize - HALF;
    const cellY = new Float64Array(m.height);
    for (let z = 0; z < m.height; z++) cellY[z] = HALF - (this.minZ + (z + 0.5) * m.cellSize);
    this.cellX = cellX;
    this.cellY = cellY;
    const flagsOff = m.sections.flags[0];
    const hCount = m.heightWidth * m.heightHeight;
    const heightsOff = m.sections.heights[0];
    if (IS_LITTLE_ENDIAN && (flagsOff & 1) === 0 && flagsOff + count * 2 <= bytes.byteLength) {
      this.flags = new Uint16Array(count);
      this.flags.set(new Uint16Array(bytes, flagsOff, count));
    } else {
      const view = new DataView(bytes);
      const flags = new Uint16Array(count);
      for (let i = 0; i < count; i++) flags[i] = view.getUint16(flagsOff + i * 2, true);
      this.flags = flags;
    }
    if (IS_LITTLE_ENDIAN && (heightsOff & 3) === 0 && heightsOff + hCount * 4 <= bytes.byteLength) {
      this.heights = new Float32Array(hCount);
      this.heights.set(new Float32Array(bytes, heightsOff, hCount));
    } else {
      const view = new DataView(bytes);
      const heights = new Float32Array(hCount);
      for (let i = 0; i < hCount; i++) heights[i] = view.getFloat32(heightsOff + i * 4, true);
      this.heights = heights;
    }
    let minH = Infinity,
      maxH = -Infinity;
    const heights = this.heights;
    for (let i = 0; i < hCount; i++) {
      const value = heights[i];
      if (!Number.isFinite(value)) throw new Error('Invalid navigation elevation');
      if (value < minH) minH = value;
      if (value > maxH) maxH = value;
    }
    this.heightRange[0] = minH;
    this.heightRange[1] = maxH;
    const bfsQueue = new Int32Array(count);
    this.brush = this.components(BRUSH, bfsQueue);
    this.gates = this.components(NEUTRAL_VISION, bfsQueue);
    const losSpecial = new Uint8Array(count);
    const flags = this.flags,
      brush = this.brush,
      gates = this.gates;
    for (let i = 0; i < count; i++) {
      const f = flags[i];
      let mask = 0;
      if ((f & WALL) !== 0 && (f & TRANSPARENT) === 0) mask = 1;
      if (brush[i] !== 0) mask |= 2;
      if (gates[i] !== 0) mask |= 4;
      losSpecial[i] = mask;
    }
    this.losSpecial = losSpecial;
    this.costs = new Float64Array(count);
    this.parents = new Int32Array(count);
    this.stamps = new Uint32Array(count);
    this.heapPos = new Int32Array(count);
  }
  private static chebyshevTransform(dist: Uint8Array, w: number, h: number): Uint8Array {
    // Exact 2-pass L-infinity (Chebyshev) distance transform to nearest 0 or OOB cell.
    for (let z = 0; z < h; z++) {
      const row = z * w;
      const prevRow = row - w;
      const hasUp = z > 0;
      for (let x = 0; x < w; x++) {
        const idx = row + x;
        const cur = dist[idx];
        if (cur === 0) continue;
        let m = 254;
        if (!hasUp || x === 0) m = 0;
        else {
          const ul = dist[prevRow + x - 1];
          if (ul < m) m = ul;
          const u = dist[prevRow + x];
          if (u < m) m = u;
          const l = dist[idx - 1];
          if (l < m) m = l;
          const ur = x + 1 < w ? dist[prevRow + x + 1] : 0;
          if (ur < m) m = ur;
        }
        const next = m + 1;
        if (next < cur) dist[idx] = next;
      }
    }
    for (let z = h - 1; z >= 0; z--) {
      const row = z * w;
      const nextRow = row + w;
      const hasDown = z + 1 < h;
      for (let x = w - 1; x >= 0; x--) {
        const idx = row + x;
        const cur = dist[idx];
        if (cur === 0) continue;
        let m = 254;
        if (!hasDown || x + 1 === w) m = 0;
        else {
          const dr = dist[nextRow + x + 1];
          if (dr < m) m = dr;
          const d = dist[nextRow + x];
          if (d < m) m = d;
          const r = dist[idx + 1];
          if (r < m) m = r;
          const dl = x > 0 ? dist[nextRow + x - 1] : 0;
          if (dl < m) m = dl;
        }
        const next = m + 1;
        if (next < cur) dist[idx] = next;
      }
    }
    return dist;
  }
  private clearance(team: Team): Uint8Array {
    let dist = team === 'blue' ? this.clearBlue : this.clearRed;
    if (dist) return dist;
    const w = this.width,
      h = this.height,
      count = w * h;
    const blockMask = WALL | STRUCTURE | (team === 'blue' ? RED_GATE : BLUE_GATE);
    const flags = this.flags;
    dist = new Uint8Array(count);
    for (let i = 0; i < count; i++) dist[i] = flags[i] & blockMask ? 0 : 255;
    NavGrid.chebyshevTransform(dist, w, h);
    if (team === 'blue') this.clearBlue = dist;
    else this.clearRed = dist;
    return dist;
  }
  private getLosClearance(): Uint8Array {
    if (this.losClear) return this.losClear;
    const w = this.width,
      h = this.height,
      count = w * h;
    const losSpecial = this.losSpecial;
    const dist = new Uint8Array(count);
    for (let i = 0; i < count; i++) dist[i] = losSpecial[i] !== 0 ? 0 : 255;
    this.losClear = NavGrid.chebyshevTransform(dist, w, h);
    return this.losClear;
  }
  private index(x: number, z: number): number {
    return x >= 0 && z >= 0 && x < this.width && z < this.height ? z * this.width + x : -1;
  }
  cell(point: Vec2): number {
    const size = this.cellSize;
    return this.index(
      Math.floor((point.x + HALF - this.minX) / size),
      Math.floor((HALF - point.y - this.minZ) / size)
    );
  }
  center(index: number): Vec2 {
    return fromRiot(
      this.minX + ((index % this.width) + 0.5) * this.cellSize,
      this.minZ + (Math.floor(index / this.width) + 0.5) * this.cellSize
    );
  }
  flagsAt(point: Vec2): number {
    const i = this.cell(point);
    return i < 0 ? WALL : this.flags[i];
  }
  inBrush(point: Vec2): boolean {
    return (this.flagsAt(point) & BRUSH) !== 0;
  }
  heightAt(point: Vec2): number {
    const m = this.metadata;
    const lx = point.x + HALF - this.minX,
      lz = HALF - point.y - this.minZ;
    const x = clamp(lx / m.heightSpacing[0], 0, m.heightWidth - 1),
      z = clamp(lz / m.heightSpacing[1], 0, m.heightHeight - 1);
    const ix = Math.floor(x),
      iz = Math.floor(z),
      tx = x - ix,
      tz = z - iz;
    const ix1 = Math.min(ix + 1, m.heightWidth - 1),
      iz1 = Math.min(iz + 1, m.heightHeight - 1);
    const row0 = iz * m.heightWidth,
      row1 = iz1 * m.heightWidth;
    return lerp(
      lerp(this.heights[row0 + ix], this.heights[row0 + ix1], tx),
      lerp(this.heights[row1 + ix], this.heights[row1 + ix1], tx),
      tz
    );
  }
  private components(mask: number, queue: Int32Array): Int32Array {
    const flags = this.flags,
      width = this.width,
      height = this.height,
      count = flags.length;
    const labels = new Int32Array(count);
    let next = 0;
    for (let start = 0; start < count; start++) {
      if (labels[start] || !(flags[start] & mask)) continue;
      let read = 0,
        write = 1;
      queue[0] = start;
      labels[start] = ++next;
      while (read < write) {
        const i = queue[read++],
          x = i % width,
          z = (i - x) / width;
        if (x > 0) {
          const j = i - 1;
          if (!labels[j] && flags[j] & mask) {
            labels[j] = next;
            queue[write++] = j;
          }
        }
        if (x + 1 < width) {
          const j = i + 1;
          if (!labels[j] && flags[j] & mask) {
            labels[j] = next;
            queue[write++] = j;
          }
        }
        if (z > 0) {
          const j = i - width;
          if (!labels[j] && flags[j] & mask) {
            labels[j] = next;
            queue[write++] = j;
          }
        }
        if (z + 1 < height) {
          const j = i + width;
          if (!labels[j] && flags[j] & mask) {
            labels[j] = next;
            queue[write++] = j;
          }
        }
      }
    }
    return labels;
  }
  private walkableLocal(
    ax: number,
    az: number,
    radius: number,
    team: Team,
    clear: Uint8Array
  ): boolean {
    const size = this.cellSize,
      width = this.width,
      height = this.height;
    if (ax < radius || az < radius || ax > width * size - radius || az > height * size - radius)
      return false;
    const pad = Math.ceil(radius / size);
    const cx = Math.floor(ax / size),
      cz = Math.floor(az / size);
    if (cx >= 0 && cz >= 0 && cx < width && cz < height && clear[cz * width + cx] > pad)
      return true;
    const threshold = radius * radius;
    const blockMask = WALL | STRUCTURE | (team === 'blue' ? RED_GATE : BLUE_GATE);
    const flags = this.flags;
    for (let dz = -pad; dz <= pad; dz++) {
      const gz = cz + dz;
      const inZ = gz >= 0 && gz < height;
      const row = gz * width;
      const bz0 = gz * size,
        bz1 = bz0 + size;
      const clampedZ = az < bz0 ? bz0 : az > bz1 ? bz1 : az;
      const ez = az - clampedZ;
      const ez2 = ez * ez;
      for (let dx = -pad; dx <= pad; dx++) {
        const gx = cx + dx;
        if (inZ && gx >= 0 && gx < width && !(flags[row + gx] & blockMask)) continue;
        const bx0 = gx * size,
          bx1 = bx0 + size;
        const clampedX = ax < bx0 ? bx0 : ax > bx1 ? bx1 : ax;
        const ex = ax - clampedX;
        if (ex * ex + ez2 <= threshold) return false;
      }
    }
    return true;
  }
  walkable(point: Vec2, radius: number, team: Team = 'blue'): boolean {
    const px = point.x,
      py = point.y;
    if (!Number.isFinite(px) || !Number.isFinite(py) || !Number.isFinite(radius) || radius < 0)
      return false;
    return this.walkableLocal(
      px + HALF - this.minX,
      HALF - py - this.minZ,
      radius,
      team,
      this.clearance(team)
    );
  }
  private lineWalkableXY(
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
    radius: number,
    team: Team
  ): boolean {
    if (
      !Number.isFinite(fromX) ||
      !Number.isFinite(fromY) ||
      !Number.isFinite(toX) ||
      !Number.isFinite(toY) ||
      !Number.isFinite(radius) ||
      radius < 0
    )
      return false;
    const ax = fromX + HALF - this.minX,
      az = HALF - fromY - this.minZ;
    const bx = toX + HALF - this.minX,
      bz = HALF - toY - this.minZ;
    const size = this.cellSize,
      width = this.width,
      height = this.height;
    const maxW = width * size - radius,
      maxH = height * size - radius;
    if (
      ax < radius ||
      az < radius ||
      ax > maxW ||
      az > maxH ||
      bx < radius ||
      bz < radius ||
      bx > maxW ||
      bz > maxH
    )
      return false;
    const pad = Math.ceil(radius / size),
      threshold = radius * radius;
    const blockMask = WALL | STRUCTURE | (team === 'blue' ? RED_GATE : BLUE_GATE);
    const clear = this.clearance(team);
    // Supercover DDA includes both side cells when a ray crosses a grid corner.
    const dx = bx - ax,
      dz = bz - az;
    let x = Math.floor(ax / size),
      z = Math.floor(az / size);
    const ex = Math.floor(bx / size),
      ez = Math.floor(bz / size);
    const dxC = ex > x ? ex - x : x - ex;
    const dzC = ez > z ? ez - z : z - ez;
    const need = pad + (dxC > dzC ? dxC : dzC) + 1;
    if (
      (x >= 0 && z >= 0 && x < width && z < height && clear[z * width + x] > need) ||
      (ex >= 0 && ez >= 0 && ex < width && ez < height && clear[ez * width + ex] > need)
    )
      return true;
    const sx = dx > 0 ? 1 : dx < 0 ? -1 : 0,
      sz = dz > 0 ? 1 : dz < 0 ? -1 : 0;
    const stepX = dx ? size / (dx < 0 ? -dx : dx) : Infinity,
      stepZ = dz ? size / (dz < 0 ? -dz : dz) : Infinity;
    let tx = dx ? ((x + (sx > 0 ? 1 : 0)) * size - ax) / dx : Infinity;
    let tz = dz ? ((z + (sz > 0 ? 1 : 0)) * size - az) / dz : Infinity;
    const maxSteps = dxC + dzC + 2;
    for (let n = 0; n <= maxSteps; n++) {
      const inBounds = x >= 0 && z >= 0 && x < width && z < height;
      const c = inBounds ? clear[z * width + x] : 0;
      if (c > pad) {
        const remX = ex > x ? ex - x : x - ex;
        const remZ = ez > z ? ez - z : z - ez;
        if (c > pad + (remX > remZ ? remX : remZ) + 1) return true;
      } else if (!this.checkWalkableCellSlow(ax, az, bx, bz, x, z, pad, threshold, blockMask)) {
        return false;
      }
      if (x === ex && z === ez) return true;
      const diff = tx - tz;
      if (diff > -1e-12 && diff < 1e-12) {
        const x1 = x + sx,
          z1 = z + sz;
        if (
          !(x1 >= 0 && z >= 0 && x1 < width && z < height && clear[z * width + x1] > pad) &&
          !this.checkWalkableCellSlow(ax, az, bx, bz, x1, z, pad, threshold, blockMask)
        )
          return false;
        if (
          !(x >= 0 && z1 >= 0 && x < width && z1 < height && clear[z1 * width + x] > pad) &&
          !this.checkWalkableCellSlow(ax, az, bx, bz, x, z1, pad, threshold, blockMask)
        )
          return false;
        x = x1;
        z = z1;
        tx += stepX;
        tz += stepZ;
      } else if (tx < tz) {
        x += sx;
        tx += stepX;
      } else {
        z += sz;
        tz += stepZ;
      }
    }
    return false;
  }
  private checkWalkableCellSlow(
    ax: number,
    az: number,
    bx: number,
    bz: number,
    cx: number,
    cz: number,
    pad: number,
    threshold: number,
    blockMask: number
  ): boolean {
    const width = this.width,
      height = this.height,
      size = this.cellSize,
      flags = this.flags;
    for (let dz = -pad; dz <= pad; dz++) {
      const gz = cz + dz;
      const inZ = gz >= 0 && gz < height;
      const row = gz * width;
      const y0 = gz * size;
      for (let dx = -pad; dx <= pad; dx++) {
        const gx = cx + dx;
        if (inZ && gx >= 0 && gx < width && !(flags[row + gx] & blockMask)) continue;
        if (segmentBoxDistance(ax, az, bx, bz, gx * size, y0, size) <= threshold) return false;
      }
    }
    return true;
  }
  lineWalkable(from: Vec2, to: Vec2, radius: number, team: Team = 'blue'): boolean {
    return this.lineWalkableXY(from.x, from.y, to.x, to.y, radius, team);
  }
  lineOfSight(from: Vec2, to: Vec2): boolean {
    const fx = from.x,
      fy = from.y,
      txp = to.x,
      typ = to.y;
    if (!Number.isFinite(fx) || !Number.isFinite(fy) || !Number.isFinite(txp) || !Number.isFinite(typ))
      return false;
    const size = this.cellSize,
      width = this.width,
      height = this.height;
    const ax = fx + HALF - this.minX,
      az = HALF - fy - this.minZ;
    const bx = txp + HALF - this.minX,
      bz = HALF - typ - this.minZ;
    let x = Math.floor(ax / size),
      z = Math.floor(az / size);
    const ex = Math.floor(bx / size),
      ez = Math.floor(bz / size);
    if (x < 0 || z < 0 || x >= width || z >= height || ex < 0 || ez < 0 || ex >= width || ez >= height)
      return false;
    const start = z * width + x,
      end = ez * width + ex;
    if (start === end) return true;
    const dxC = ex > x ? ex - x : x - ex;
    const dzC = ez > z ? ez - z : z - ez;
    const losClear = this.losClear ?? this.getLosClearance();
    const clearNeed = (dxC > dzC ? dxC : dzC) + 1;
    if (losClear[start] > clearNeed || losClear[end] > clearNeed) return true;
    const losSpecial = this.losSpecial,
      brushLabels = this.brush,
      gateLabels = this.gates;
    const brush = brushLabels[start];
    if ((losSpecial[end] & 2) !== 0 && brushLabels[end] !== brush) return false;
    const slot = (Math.imul(start, 2654435761) ^ Math.imul(end, 40503)) & 2047;
    const cached = this.losCacheRes[slot];
    if (
      cached !== 0 &&
      this.losCacheAX[slot] === fx &&
      this.losCacheAY[slot] === fy &&
      this.losCacheBX[slot] === txp &&
      this.losCacheBY[slot] === typ
    )
      return cached === 2;
    const sourceGate = gateLabels[start],
      targetGate = gateLabels[end];
    // Supercover DDA includes both side cells when a ray crosses a grid corner.
    const dx = bx - ax,
      dz = bz - az;
    const sx = dx > 0 ? 1 : dx < 0 ? -1 : 0,
      sz = dz > 0 ? 1 : dz < 0 ? -1 : 0;
    const stepX = dx ? size / (dx < 0 ? -dx : dx) : Infinity,
      stepZ = dz ? size / (dz < 0 ? -dz : dz) : Infinity;
    let tx = dx ? ((x + (sx > 0 ? 1 : 0)) * size - ax) / dx : Infinity;
    let tz = dz ? ((z + (sz > 0 ? 1 : 0)) * size - az) / dz : Infinity;
    const maxSteps = dxC + dzC + 2;
    let visible = false;
    for (let n = 0; n <= maxSteps; n++) {
      if ((x | z) < 0 || x >= width || z >= height) break;
      const i = z * width + x;
      const s = losSpecial[i];
      if (s !== 0) {
        if ((s & 1) !== 0 && i !== end) break;
        if ((s & 2) !== 0 && brushLabels[i] !== brush) break;
        if ((s & 4) !== 0 && gateLabels[i] !== sourceGate && gateLabels[i] !== targetGate) break;
      } else {
        const remX = ex > x ? ex - x : x - ex;
        const remZ = ez > z ? ez - z : z - ez;
        if (losClear[i] > (remX > remZ ? remX : remZ) + 1) {
          visible = true;
          break;
        }
      }
      if (x === ex && z === ez) {
        visible = true;
        break;
      }
      const diff = tx - tz;
      if (diff > -1e-12 && diff < 1e-12) {
        const x1 = x + sx;
        if (x1 < 0 || x1 >= width) break;
        const i1 = z * width + x1;
        const s1 = losSpecial[i1];
        if (s1 !== 0) {
          if ((s1 & 1) !== 0 && i1 !== end) break;
          if ((s1 & 2) !== 0 && brushLabels[i1] !== brush) break;
          if ((s1 & 4) !== 0 && gateLabels[i1] !== sourceGate && gateLabels[i1] !== targetGate)
            break;
        }
        const z2 = z + sz;
        if (z2 < 0 || z2 >= height) break;
        const i2 = z2 * width + x;
        const s2 = losSpecial[i2];
        if (s2 !== 0) {
          if ((s2 & 1) !== 0 && i2 !== end) break;
          if ((s2 & 2) !== 0 && brushLabels[i2] !== brush) break;
          if ((s2 & 4) !== 0 && gateLabels[i2] !== sourceGate && gateLabels[i2] !== targetGate)
            break;
        }
        x = x1;
        z = z2;
        tx += stepX;
        tz += stepZ;
      } else if (tx < tz) {
        x += sx;
        tx += stepX;
      } else {
        z += sz;
        tz += stepZ;
      }
    }
    this.losCacheAX[slot] = fx;
    this.losCacheAY[slot] = fy;
    this.losCacheBX[slot] = txp;
    this.losCacheBY[slot] = typ;
    this.losCacheRes[slot] = visible ? 2 : 1;
    return visible;
  }
  private passable(radius: number, team: Team): Uint8Array {
    const key = `${radius}:${team}`;
    let result = this.passability.get(key);
    if (!result) {
      const width = this.width,
        height = this.height,
        size = this.cellSize;
      const clear = this.clearance(team);
      const pad = Math.ceil(radius / size);
      result = new Uint8Array(width * height);
      for (let z = 0; z < height; z++) {
        const row = z * width;
        const az = (z + 0.5) * size;
        for (let x = 0; x < width; x++) {
          const i = row + x;
          const c = clear[i];
          if (c === 0) continue;
          if (c > pad) {
            result[i] = 1;
            continue;
          }
          const rx = this.minX + (x + 0.5) * size;
          const rz = this.minZ + az;
          if (
            this.walkableLocal(
              rx - HALF + HALF - this.minX,
              HALF - (HALF - rz) - this.minZ,
              radius,
              team,
              clear
            )
          )
            result[i] = 1;
        }
      }
      this.passability.set(key, result);
    }
    return result;
  }
  private edgeCache(radius: number, team: Team): Uint16Array {
    const key = `${radius}:${team}`;
    let cache = this.edgePassability.get(key);
    if (!cache) {
      cache = new Uint16Array(this.flags.length);
      this.edgePassability.set(key, cache);
    }
    return cache;
  }
  reachable(point: Vec2, radius: number, team: Team = 'blue'): Vec2 {
    // Callers may pass a Unit as a Vec2. Navigation owns positions only: copying
    // the entire entity leaks combat state into paths and invalidates saves.
    if (this.walkable(point, radius, team)) return { x: point.x, y: point.y };
    if (!Number.isFinite(point.x) || !Number.isFinite(point.y) || !Number.isFinite(radius) || radius < 0)
      throw new Error('Invalid navigation request');
    const passable = this.passable(radius, team);
    const width = this.width,
      height = this.height,
      size = this.cellSize,
      minX = this.minX,
      minZ = this.minZ,
      fx = (point.x + HALF - minX) / size - 0.5,
      fz = (HALF - point.y - minZ) / size - 0.5,
      cx = clamp(Math.round(fx), 0, width - 1),
      cz = clamp(Math.round(fz), 0, height - 1),
      maxRing = Math.max(cx, width - 1 - cx, cz, height - 1 - cz);
    let best = -1,
      score = Infinity;
    const visit = (x: number, z: number) => {
      const i = z * width + x;
      if (!passable[i]) return;
      const px = minX + (x + 0.5) * size - HALF,
        py = HALF - (minZ + (z + 0.5) * size),
        d = (px - point.x) ** 2 + (py - point.y) ** 2;
      if (d < score || (d === score && i < best)) {
        best = i;
        score = d;
      }
    };
    for (let ring = 0; ring <= maxRing; ring++) {
      if (best >= 0) {
        // Any cell at Chebyshev distance >= ring has |x-cx| >= ring or |z-cz| >= ring.
        // Stop once the nearest reachable ring boundary strictly exceeds current best score.
        let minEdge = Infinity;
        if (cx - ring >= 0) minEdge = Math.min(minEdge, Math.max(0, (fx - (cx - ring)) * size));
        if (cx + ring < width) minEdge = Math.min(minEdge, Math.max(0, (cx + ring - fx) * size));
        if (cz - ring >= 0) minEdge = Math.min(minEdge, Math.max(0, (fz - (cz - ring)) * size));
        if (cz + ring < height) minEdge = Math.min(minEdge, Math.max(0, (cz + ring - fz) * size));
        if (minEdge * minEdge > score) break;
      }
      if (ring === 0) {
        visit(cx, cz);
        continue;
      }
      const x0 = Math.max(0, cx - ring),
        x1 = Math.min(width - 1, cx + ring),
        z0 = Math.max(0, cz - ring),
        z1 = Math.min(height - 1, cz + ring);
      if (cz - ring >= 0) for (let x = x0; x <= x1; x++) visit(x, cz - ring);
      if (cz + ring < height) for (let x = x0; x <= x1; x++) visit(x, cz + ring);
      const iz0 = cz - ring >= 0 ? z0 + 1 : z0,
        iz1 = cz + ring < height ? z1 - 1 : z1;
      if (cx - ring >= 0) for (let z = iz0; z <= iz1; z++) visit(cx - ring, z);
      if (cx + ring < width) for (let z = iz0; z <= iz1; z++) visit(cx + ring, z);
    }
    if (best < 0) throw new Error('No walkable navigation cells');
    return this.center(best);
  }
  private static avoidClear(avoid: readonly NavigationCircle[], a: Vec2, b: Vec2): boolean {
    for (let i = 0; i < avoid.length; i++)
      if (segmentDistance(avoid[i], a, b) < avoid[i].radius) return false;
    return true;
  }
  findPath(
    from: Vec2,
    requested: Vec2,
    radius: number,
    team: Team = 'blue',
    avoid: readonly NavigationCircle[] = []
  ): Vec2[] {
    const hasAvoid = avoid.length > 0;
    if (hasAvoid) {
      for (let i = 0; i < avoid.length; i++) {
        const c = avoid[i];
        if (!Number.isFinite(c.x) || !Number.isFinite(c.y) || !Number.isFinite(c.radius) || c.radius < 0)
          throw new Error('Invalid navigation exclusion');
      }
    }
    const start = this.reachable(from, radius, team),
      end = this.reachable(requested, radius, team);
    const startX = start.x,
      startY = start.y,
      endX = end.x,
      endY = end.y;
    if (hasAvoid) {
      for (let i = 0; i < avoid.length; i++) {
        const c = avoid[i];
        if (distance(start, c) < c.radius || distance(end, c) < c.radius) return [];
      }
    }
    if (
      this.lineWalkableXY(startX, startY, endX, endY, radius, team) &&
      (!hasAvoid || NavGrid.avoidClear(avoid, start, end))
    )
      return [end];
    const clear = this.clearance(team),
      pad = Math.ceil(radius / this.cellSize);
    const passable = this.passable(radius, team),
      edges = this.edgeCache(radius, team),
      ei = this.cell(end),
      width = this.width,
      height = this.height,
      size = this.cellSize,
      cellX = this.cellX,
      cellY = this.cellY;
    let si = this.cell(start);
    const curPt: Vec2 = { x: 0, y: 0 };
    const nextPt: Vec2 = { x: 0, y: 0 };
    // Connect arbitrary endpoints to the grid without jumping through a wall.
    const siInitX = si % width;
    const siX = cellX[siInitX],
      siY = cellY[(si - siInitX) / width];
    if (
      !passable[si] ||
      !this.lineWalkableXY(startX, startY, siX, siY, radius, team) ||
      (hasAvoid && ((nextPt.x = siX), (nextPt.y = siY), !NavGrid.avoidClear(avoid, start, nextPt)))
    ) {
      const origin = si,
        ox = origin % width,
        oz = (origin - ox) / width;
      let score = Infinity;
      si = -1;
      for (let dz = -4; dz <= 4; dz++) {
        const gz = oz + dz;
        if (gz < 0 || gz >= height) continue;
        const row = gz * width;
        const py = cellY[gz];
        for (let dx = -4; dx <= 4; dx++) {
          const gx = ox + dx;
          if (gx < 0 || gx >= width) continue;
          const i = row + gx;
          if (!passable[i]) continue;
          const px = cellX[gx];
          const d = Math.hypot(startX - px, startY - py);
          if (
            d < score &&
            this.lineWalkableXY(startX, startY, px, py, radius, team) &&
            (!hasAvoid ||
              ((nextPt.x = px), (nextPt.y = py), NavGrid.avoidClear(avoid, start, nextPt)))
          ) {
            si = i;
            score = d;
          }
        }
      }
      if (si < 0) return [];
    }
    const teamCode = team === 'blue' ? 0 : 1;
    const cacheSlot = !hasAvoid
      ? (Math.imul(si, 2654435761) ^ Math.imul(ei, 40503) ^ Math.imul(radius | 0, 127) ^ teamCode) &
        511
      : -1;
    let rawBuf: Int32Array = this.rawPathBuf;
    let rawLen = 0;
    let arrived = false;
    if (
      !hasAvoid &&
      this.pathCacheSi[cacheSlot] === si &&
      this.pathCacheEi[cacheSlot] === ei &&
      this.pathCacheEndX[cacheSlot] === endX &&
      this.pathCacheEndY[cacheSlot] === endY &&
      this.pathCacheRadius[cacheSlot] === radius &&
      this.pathCacheTeam[cacheSlot] === teamCode
    ) {
      const cached = this.pathCacheCells[cacheSlot];
      if (cached !== null) {
        rawBuf = cached;
        rawLen = cached.length;
        arrived = true;
      }
    }
    if (rawLen === 0) {
      if (this.generation >= 0xfffffffe) {
        this.stamps.fill(0);
        this.generation = 0;
      }
      const stamp = (this.generation += 2) - 1;
      const closedStamp = stamp + 1;
      const costs = this.costs,
        stamps = this.stamps,
        parents = this.parents,
        heapPos = this.heapPos;
      costs[si] = 0;
      stamps[si] = stamp;
      parents[si] = -1;
      let heapIdx = this.heapIndex,
        heapSc = this.heapScore,
        heapLen = 1;
      const initialDist = Math.hypot(startX - endX, startY - endY);
      heapIdx[0] = si;
      heapSc[0] = initialDist;
      heapPos[si] = 0;
      let best = si,
        nearest = initialDist;
      const goalSnap = size * 2;
      const diagStep = size * Math.SQRT2;
      const openNeed = pad + 1;
      while (heapLen > 0) {
        const i = heapIdx[0];
        stamps[i] = closedStamp;
        heapPos[i] = -1;
        heapLen--;
        if (heapLen > 0) {
          const lastIdx = heapIdx[heapLen];
          const lastScore = heapSc[heapLen];
          let p = 0;
          while (true) {
            const c0 = (p << 2) + 1;
            if (c0 >= heapLen) break;
            let bestChild = c0;
            let bestSc = heapSc[c0];
            let bestId = heapIdx[c0];
            if (c0 + 3 < heapLen) {
              const sc1 = heapSc[c0 + 1];
              if (sc1 <= bestSc) {
                const id1 = heapIdx[c0 + 1];
                if (sc1 < bestSc || id1 < bestId) {
                  bestSc = sc1;
                  bestId = id1;
                  bestChild = c0 + 1;
                }
              }
              const sc2 = heapSc[c0 + 2];
              if (sc2 <= bestSc) {
                const id2 = heapIdx[c0 + 2];
                if (sc2 < bestSc || id2 < bestId) {
                  bestSc = sc2;
                  bestId = id2;
                  bestChild = c0 + 2;
                }
              }
              const sc3 = heapSc[c0 + 3];
              if (sc3 <= bestSc) {
                const id3 = heapIdx[c0 + 3];
                if (sc3 < bestSc || id3 < bestId) {
                  bestSc = sc3;
                  bestId = id3;
                  bestChild = c0 + 3;
                }
              }
            } else {
              for (let c = c0 + 1; c < heapLen; c++) {
                const sc = heapSc[c];
                if (sc <= bestSc) {
                  const id = heapIdx[c];
                  if (sc < bestSc || id < bestId) {
                    bestSc = sc;
                    bestId = id;
                    bestChild = c;
                  }
                }
              }
            }
            if (!(bestSc < lastScore || (bestSc === lastScore && bestId < lastIdx))) break;
            heapIdx[p] = bestId;
            heapSc[p] = bestSc;
            heapPos[bestId] = p;
            p = bestChild;
          }
          heapIdx[p] = lastIdx;
          heapSc[p] = lastScore;
          heapPos[lastIdx] = p;
        }
        const currentCost = costs[i];
        const x = i % width,
          z = (i - x) / width;
        const curX = cellX[x],
          curY = cellY[z];
        const rdx = curX - endX,
          rdy = curY - endY;
        const maxCheck = nearest > goalSnap ? nearest : goalSnap;
        if (i === ei || rdx * rdx + rdy * rdy <= maxCheck * maxCheck * 1.000001) {
          const remaining = Math.hypot(rdx, rdy);
          if (remaining < nearest) {
            best = i;
            nearest = remaining;
          }
          if (i === ei || remaining < goalSnap) {
            if (
              this.lineWalkableXY(curX, curY, endX, endY, radius, team) &&
              (!hasAvoid ||
                ((curPt.x = curX), (curPt.y = curY), NavGrid.avoidClear(avoid, curPt, end)))
            ) {
              best = i;
              arrived = true;
              break;
            }
          }
        }
        if (heapLen + 8 > heapIdx.length) {
          const nextCap = heapIdx.length * 2;
          const ni = new Int32Array(nextCap);
          const ns = new Float64Array(nextCap);
          ni.set(heapIdx);
          ns.set(heapSc);
          heapIdx = this.heapIndex = ni;
          heapSc = this.heapScore = ns;
        }
        if (clear[i] > openNeed && !hasAvoid) {
          // Every 8-neighbor and both orthogonal corners are strictly in-bounds and have clear > pad.
          for (let dz = -1; dz <= 1; dz++) {
            const nz = z + dz;
            const nRow = nz * width;
            const dyE = cellY[nz] - endY;
            const dyE2 = dyE * dyE;
            const step0 = dz !== 0 ? diagStep : size;
            for (let dx = -1; dx <= 1; dx++) {
              if (!dx && !dz) continue;
              const nx = x + dx;
              const next = nRow + nx;
              const st = stamps[next];
              if (st === closedStamp) continue;
              const cost = currentCost + (dx !== 0 ? step0 : size);
              let hp: number;
              if (st === stamp) {
                if (cost >= costs[next]) continue;
                hp = heapPos[next];
              } else {
                stamps[next] = stamp;
                hp = heapLen++;
              }
              costs[next] = cost;
              parents[next] = i;
              const dxE = cellX[nx] - endX;
              const score = cost + Math.sqrt(dxE * dxE + dyE2);
              while (hp > 0) {
                const parent = (hp - 1) >> 2;
                const ps = heapSc[parent];
                if (score > ps) break;
                const pi = heapIdx[parent];
                if (score === ps && next >= pi) break;
                heapIdx[hp] = pi;
                heapSc[hp] = ps;
                heapPos[pi] = hp;
                hp = parent;
              }
              heapIdx[hp] = next;
              heapSc[hp] = score;
              heapPos[next] = hp;
            }
          }
          continue;
        }
        const curOpen = clear[i] > pad;
        let dir = 0;
        for (let dz = -1; dz <= 1; dz++) {
          const nz = z + dz;
          for (let dx = -1; dx <= 1; dx++) {
            if (!dx && !dz) continue;
            const shift = dir++ << 1;
            const nx = x + dx;
            if (nx < 0 || nz < 0 || nx >= width || nz >= height) continue;
            const next = nz * width + nx;
            const st = stamps[next];
            if (st === closedStamp) continue;
            if (
              !passable[next] ||
              (dx && dz && (!passable[z * width + nx] || !passable[nz * width + x]))
            )
              continue;
            const cost = currentCost + (dx && dz ? diagStep : size);
            if (st === stamp && cost >= costs[next]) continue;
            const nextX = cellX[nx],
              nextY = cellY[nz];
            let edgeState = (edges[i] >>> shift) & 3;
            if (edgeState === 0) {
              if (
                curOpen &&
                clear[next] > pad &&
                (!dx || !dz || (clear[z * width + nx] > pad && clear[nz * width + x] > pad))
              ) {
                edgeState = 2;
              } else {
                edgeState = this.lineWalkableXY(curX, curY, nextX, nextY, radius, team) ? 2 : 1;
              }
              edges[i] |= edgeState << shift;
            }
            if (edgeState === 1) continue;
            if (hasAvoid) {
              curPt.x = curX;
              curPt.y = curY;
              nextPt.x = nextX;
              nextPt.y = nextY;
              if (!NavGrid.avoidClear(avoid, curPt, nextPt)) continue;
            }
            let hp: number;
            if (st === stamp) {
              hp = heapPos[next];
            } else {
              stamps[next] = stamp;
              hp = heapLen++;
            }
            costs[next] = cost;
            parents[next] = i;
            const dxE = nextX - endX;
            const dyE = nextY - endY;
            const score = cost + Math.sqrt(dxE * dxE + dyE * dyE);
            while (hp > 0) {
              const parent = (hp - 1) >> 2;
              const ps = heapSc[parent];
              if (score > ps) break;
              const pi = heapIdx[parent];
              if (score === ps && next >= pi) break;
              heapIdx[hp] = pi;
              heapSc[hp] = ps;
              heapPos[pi] = hp;
              hp = parent;
            }
            heapIdx[hp] = next;
            heapSc[hp] = score;
            heapPos[next] = hp;
          }
        }
      }
      for (let i = best; i !== -1; i = parents[i]) {
        if (rawLen === this.rawPathBuf.length) {
          const grown = new Int32Array(rawLen * 2);
          grown.set(this.rawPathBuf);
          this.rawPathBuf = grown;
        }
        this.rawPathBuf[rawLen++] = i;
      }
      rawBuf = this.rawPathBuf;
      if (!hasAvoid && arrived && rawLen > 0) {
        this.pathCacheSi[cacheSlot] = si;
        this.pathCacheEi[cacheSlot] = ei;
        this.pathCacheEndX[cacheSlot] = endX;
        this.pathCacheEndY[cacheSlot] = endY;
        this.pathCacheRadius[cacheSlot] = radius;
        this.pathCacheTeam[cacheSlot] = teamCode;
        this.pathCacheCells[cacheSlot] = rawBuf.slice(0, rawLen);
      }
    }
    const totalRaw = rawLen + (arrived ? 1 : 0);
    // Greedy visibility smoothing preserves continuous radius clearance.
    const result: Vec2[] = [];
    let anchorX = startX,
      anchorY = startY,
      index = 0;
    while (index < totalRaw) {
      let last = index;
      while (last + 1 < totalRaw) {
        const nextIdx = last + 1;
        let nx: number, ny: number;
        if (nextIdx < rawLen) {
          const cell = rawBuf[rawLen - 1 - nextIdx];
          const cx = cell % width;
          nx = cellX[cx];
          ny = cellY[(cell - cx) / width];
        } else {
          nx = endX;
          ny = endY;
        }
        if (!this.lineWalkableXY(anchorX, anchorY, nx, ny, radius, team)) break;
        if (hasAvoid) {
          curPt.x = anchorX;
          curPt.y = anchorY;
          nextPt.x = nx;
          nextPt.y = ny;
          if (!NavGrid.avoidClear(avoid, curPt, nextPt)) break;
        }
        last = nextIdx;
      }
      let lx: number, ly: number;
      if (last < rawLen) {
        const cell = rawBuf[rawLen - 1 - last];
        const cx = cell % width;
        lx = cellX[cx];
        ly = cellY[(cell - cx) / width];
      } else {
        lx = endX;
        ly = endY;
      }
      if (Math.hypot(anchorX - lx, anchorY - ly) > 0.01) {
        result.push(last === rawLen ? end : { x: lx, y: ly });
      }
      anchorX = lx;
      anchorY = ly;
      index = last + 1;
    }
    return result;
  }
}
