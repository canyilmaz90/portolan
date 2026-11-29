// Land-guided recutting of ruled county borders: modern surveyed state/colonial lines (parallels, meridians,
// panhandles, rectangular corners) and straight Voronoi cuts from cutBySeeds are recut along real rivers, mountain
// ridges, escarpments, arid wadis, and desert/vegetation edges from the terrain pyramid and Natural Earth rivers.
//
// Only corridors around ruled border stretches (and junctions where only ruled borders meet) are unlocked; coastlines,
// natural/historic borders, and every county's seat, harbor and landmarks stay locked so untouched regions (such as
// northern Italy, France, Germany, Britain or Japan) never move a vertex and content:check stays green.

import { existsSync } from "node:fs";
import { join } from "node:path";
import type { Feature, FeatureCollection, LineString, MultiLineString, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import sharp from "sharp";
import { feature } from "topojson-client";
import type { GeometryCollection, GeometryObject, Topology } from "topojson-specification";
import { containsPoint, polygonsOf } from "./geom.ts";
import { ROOT } from "./paths.ts";
import { interiorPoint } from "./places.ts";
import { KM_PER_DEG } from "./sphere.ts";
import { dropStrays, type Stray } from "./subregions.ts";
import { HEIGHT_LEVELS, TILE_PX, tileGrid } from "./terrain.ts";
import { type Grid, rasterize } from "./terrain-stats.ts";
import type { RiverProps } from "./water.ts";

type Shape = Polygon | MultiPolygon;
type Part = Feature<Shape, { id: string; region: string }>;
type RiverFeature = Feature<LineString | MultiLineString, RiverProps>;

const RAD = Math.PI / 180;
const STATS_LEVEL = Math.min(3, HEIGHT_LEVELS - 1);

/** A single segment longer than this (km) with no vertices in between is ruled. */
const RULED_SEG_KM = 15;
/** A multi-vertex run at least this long (km) within RULED_DEV_KM / RULED_DEV_RATIO of its chord is ruled. */
const RULED_RUN_KM = 22;
const RULED_DEV_KM = 2.2;
const RULED_DEV_RATIO = 0.018;
/** Consecutive ruled runs on the same arc separated by less than this (km) merge (catches small survey jogs). */
const RULED_MERGE_GAP_KM = 6;
/** Corridor half-width around a ruled run of length L: clamp(CORRIDOR_SHARE * L, CORRIDOR_MIN_KM, CORRIDOR_MAX_KM). */
const CORRIDOR_SHARE = 0.36;
const CORRIDOR_MIN_KM = 20;
const CORRIDOR_MAX_KM = 175;
/** Distance over which the corridor tapers to 0 when approaching a locked (natural or coastal) junction. */
const TAPER_MAX_KM = 22;
/** Safety lock radii (km): ALL pixels around a place stay untouched; own-county pixels stay locked wider. */
const PLACE_ALL_LOCK_KM = 10;
const PLACE_OWN_LOCK_KM = 16;
/** Safety lock buffer (km) around non-ruled shared borders so natural borders never shift. */
const NATURAL_LOCK_KM = 6;
/** Barrier encoding scale in Uint8Array (tenths of a cost unit, 0..25.5). */
const BARRIER_SCALE = 10;

const distKm = (a: readonly number[], b: readonly number[]): number => {
  const k = Math.cos(((a[1]! + b[1]!) * 0.5) * RAD);
  return Math.hypot((b[0]! - a[0]!) * k * KM_PER_DEG, (b[1]! - a[1]!) * KM_PER_DEG);
};

const segDistKm = (p: readonly number[], a: readonly number[], b: readonly number[]): number => {
  const k = Math.cos(p[1]! * RAD);
  const [ax, ay] = [(a[0]! - p[0]!) * k * KM_PER_DEG, (a[1]! - p[1]!) * KM_PER_DEG];
  const [bx, by] = [(b[0]! - p[0]!) * k * KM_PER_DEG, (b[1]! - p[1]!) * KM_PER_DEG];
  const [dx, dy] = [bx - ax, by - ay];
  const t = Math.max(0, Math.min(1, -(ax * dx + ay * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(ax + t * dx, ay + t * dy);
};

/**
 * Maximal ruled (straight) sub-runs `[startIndex, endIndex, lengthKm]` along a border polyline.
 * Catches both single long chords (Voronoi cuts, unsubdivided ADM1 edges) and multi-point parallels/meridians.
 */
export function findRuledRuns(pts: readonly Position[]): [number, number, number][] {
  const n = pts.length;
  if (n < 2) return [];
  const raw: [number, number, number][] = [];
  let i = 0;
  while (i < n - 1) {
    // Ignore antimeridian seam segments.
    if (Math.abs(Math.abs(pts[i]![0]!) - 180) < 0.05 && Math.abs(Math.abs(pts[i + 1]![0]!) - 180) < 0.05) {
      i++;
      continue;
    }
    let bestJ = -1;
    for (let j = i + 1; j < n; j++) {
      if (Math.abs(Math.abs(pts[j]![0]!) - 180) < 0.05 && Math.abs(Math.abs(pts[j - 1]![0]!) - 180) < 0.05) break;
      const chord = distKm(pts[i]!, pts[j]!);
      if (j === i + 1) {
        if (chord >= RULED_SEG_KM) bestJ = j;
        continue;
      }
      if (chord < RULED_SEG_KM) continue;
      let maxDev = 0;
      const limit = Math.min(RULED_DEV_KM, RULED_DEV_RATIO * chord);
      for (let m = i + 1; m < j; m++) {
        const d = segDistKm(pts[m]!, pts[i]!, pts[j]!);
        if (d > maxDev) {
          maxDev = d;
          if (maxDev > limit) break;
        }
      }
      if (maxDev <= limit) {
        if (chord >= RULED_RUN_KM) bestJ = j;
      } else if (maxDev > limit * 3 && bestJ >= 0) {
        break;
      }
    }
    if (bestJ >= 0) {
      raw.push([i, bestJ, distKm(pts[i]!, pts[bestJ]!)]);
      i = bestJ;
    } else {
      i++;
    }
  }
  if (raw.length <= 1) return raw;
  // Merge consecutive ruled runs separated by a small survey jog.
  const merged: [number, number, number][] = [raw[0]!];
  for (let k = 1; k < raw.length; k++) {
    const prev = merged[merged.length - 1]!;
    const cur = raw[k]!;
    let gap = 0;
    for (let m = prev[1]; m < cur[0]; m++) gap += distKm(pts[m]!, pts[m + 1]!);
    if (gap <= RULED_MERGE_GAP_KM) {
      prev[1] = cur[1];
      prev[2] = distKm(pts[prev[0]]!, pts[prev[1]]!);
    } else {
      merged.push(cur);
    }
  }
  return merged;
}

/** Deterministic smooth 2D value noise in [0, 1] for organic curvature across featureless plains and sand seas. */
function hash2(ix: number, iy: number): number {
  let h = (ix * 374761393 + iy * 668265263) | 0;
  h = ((h ^ (h >>> 13)) * 1274126177) | 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}

function valueNoise(x: number, y: number): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const ux = fx * fx * (3 - 2 * fx);
  const uy = fy * fy * (3 - 2 * fy);
  const a = hash2(ix, iy);
  const b = hash2(ix + 1, iy);
  const c = hash2(ix, iy + 1);
  const d = hash2(ix + 1, iy + 1);
  return (a + (b - a) * ux) * (1 - uy) + (c + (d - c) * ux) * uy;
}

/** Multi-scale organic base cost factor evaluated in lon/lat degrees; stronger in flat featureless deserts/steppes. */
function organicFactor(lon: number, lat: number, barrierCost: number): number {
  const k = Math.max(0.15, Math.cos(lat * RAD));
  const x = lon * k;
  const y = lat;
  const n0 = valueNoise(x * 0.24 - 5.2, y * 0.24 + 13.7); // ~450 km macro erg/plateau sweeps
  const n1 = valueNoise(x * 0.62 + 11.3, y * 0.62 - 7.1); // ~180 km waves
  const n2 = valueNoise(x * 1.8 - 23.7, y * 1.8 + 19.4); // ~60 km waves
  const n3 = valueNoise(x * 4.5 + 3.9, y * 4.5 + 41.2); // ~25 km waves
  const n = 0.36 * n0 + 0.34 * n1 + 0.20 * n2 + 0.10 * n3;
  // In flat ground with little elevation/river signal, let macro waves bend desert frontiers generously;
  // near real rivers or mountain ridges, keep organic modulation gentle so the landform dominates.
  const flat = Math.max(0, 1 - barrierCost / 3.0);
  const lo = 0.78 - 0.42 * flat; // 0.36 in flat desert, 0.78 on strong landforms
  const hi = 1.42 + 1.08 * flat; // 2.50 in flat desert, 1.42 on strong landforms
  return lo + (hi - lo) * n;
}

/**
 * Builds the terrain barrier grid (Uint8Array, w * h, encoded as round(cost * BARRIER_SCALE)) from:
 * - elevation slope, ridge crests (watershed divides), and arid wadi troughs (`heights`);
 * - desert / vegetation biome-edge gradients (`build/terrain/cover/3` and `color/3`, streamed tile-by-tile);
 * - Natural Earth rivers (supercover-rasterized so diagonal steps cannot leak across a river).
 */
export async function buildTerrainBarrier(heights: Grid, rivers: readonly RiverFeature[]): Promise<Uint8Array> {
  const { w, h, height } = heights;
  const total = w * h;
  const barrier = new Float32Array(total);

  // 1. Separable box-smoothed elevation (radius 5 cells ≈ 18 km) for ridges (watersheds) and wadi troughs.
  const R = 5;
  const tmp = new Float32Array(total);
  const smooth = new Float32Array(total);
  for (let y = 0; y < h; y++) {
    const row = y * w;
    let sum = 0;
    for (let dx = -R; dx <= R; dx++) sum += height[row + ((dx + w) % w)]!;
    const inv = 1 / (2 * R + 1);
    for (let x = 0; x < w; x++) {
      tmp[row + x] = sum * inv;
      sum += height[row + ((x + R + 1) % w)]! - height[row + ((x - R + w) % w)]!;
    }
  }
  const inv = 1 / (2 * R + 1);
  for (let x = 0; x < w; x++) {
    let sum = 0;
    for (let dy = -R; dy <= R; dy++) sum += tmp[Math.max(0, Math.min(h - 1, dy)) * w + x]!;
    for (let y = 0; y < h; y++) {
      smooth[y * w + x] = sum * inv;
      sum += tmp[Math.min(h - 1, y + R + 1) * w + x]! - tmp[Math.max(0, y - R) * w + x]!;
    }
  }

  // 2. Aridity + biome-edge gradient streamed tile-by-tile from cover & color tiles (level 3).
  const arid = new Uint8Array(total);
  const { cols, rows } = tileGrid(STATS_LEVEL);
  const coverDir = join(ROOT, `build/terrain/cover/${STATS_LEVEL}`);
  const colorDir = join(ROOT, `build/terrain/color/${STATS_LEVEL}`);
  if (w === cols * TILE_PX && h === rows * TILE_PX && existsSync(coverDir) && existsSync(colorDir)) {
    for (let ty = 0; ty < rows; ty++) {
      for (let tx = 0; tx < cols; tx++) {
        const cf = join(coverDir, `${tx}-${ty}.webp`);
        const lf = join(colorDir, `${tx}-${ty}.webp`);
        if (!existsSync(cf) || !existsSync(lf)) continue;
        const [cov, col] = await Promise.all([
          sharp(cf).removeAlpha().raw().toBuffer(),
          sharp(lf).removeAlpha().raw().toBuffer(),
        ]);
        // Local aridity index per pixel in this tile, then gradient over 3 px step.
        const idxBuf = new Float32Array(TILE_PX * TILE_PX);
        for (let i = 0; i < TILE_PX * TILE_PX; i++) {
          const veg = (cov[i * 3]! + cov[i * 3 + 1]!) / 255; // 0..2
          const r = col[i * 3]!;
          const g = col[i * 3 + 1]!;
          const b = col[i * 3 + 2]!;
          const lum = (0.3 * r + 0.59 * g + 0.11 * b) / 255;
          const warm = Math.max(0, (r - b) / 255);
          // High in bright warm bare sand/desert, low in green forest/cropland/wetlands.
          idxBuf[i] = lum * 0.65 + warm * 0.55 - veg * 0.55;
          if (veg < 0.12 && cov[i * 3 + 2]! >= 64) {
            arid[(ty * TILE_PX + Math.floor(i / TILE_PX)) * w + tx * TILE_PX + (i % TILE_PX)] = 1;
          }
        }
        const S = 2;
        for (let y = S; y < TILE_PX - S; y++) {
          const gy = ty * TILE_PX + y;
          const rowOut = gy * w + tx * TILE_PX;
          const rowIn = y * TILE_PX;
          for (let x = S; x < TILE_PX - S; x++) {
            const gx = idxBuf[rowIn + x + S]! - idxBuf[rowIn + x - S]!;
            const gyy = idxBuf[(y + S) * TILE_PX + x]! - idxBuf[(y - S) * TILE_PX + x]!;
            const gmag = Math.hypot(gx, gyy);
            if (gmag > 0.04) {
              barrier[rowOut + x] = barrier[rowOut + x]! + 4.8 * Math.min(1, (gmag - 0.04) / 0.22);
            }
          }
        }
      }
    }
  }

  // 3. Slope, ridge crests (watersheds), and arid wadis/depression rims from elevation.
  for (let y = 1; y < h - 1; y++) {
    const row = y * w;
    for (let x = 0; x < w; x++) {
      const i = row + x;
      const elev = height[i]!;
      const xl = (x - 1 + w) % w;
      const xr = (x + 1) % w;
      const slope = Math.hypot(height[row + xr]! - height[row + xl]!, height[(y + 1) * w + x]! - height[(y - 1) * w + x]!);
      let cost = 5.5 * (slope / (slope + 140));
      const diff = elev - smooth[i]!;
      if (diff > 5) {
        cost += 4.5 * (diff / (diff + 85));
      } else if (diff < -10 && arid[i] === 1) {
        // Arid wadi or oasis depression rim.
        const trough = -diff;
        cost += 4.2 * (trough / (trough + 55));
      }
      barrier[i] = barrier[i]! + cost;
    }
  }

  // 4. Rivers: supercover-rasterized so diagonal Dijkstra moves cannot jump a river for free.
  const markRiver = (x: number, y: number, weight: number) => {
    if (y < 0 || y >= h) return;
    const i = y * w + ((x % w) + w) % w;
    if (weight > barrier[i]!) barrier[i] = weight;
  };
  for (const river of rivers) {
    const rank = river.properties.rank ?? 10;
    const weight = rank <= 2 ? 15.0 : rank <= 5 ? 11.0 : rank <= 8 ? 7.5 : 5.0;
    const lines = river.geometry.type === "LineString" ? [river.geometry.coordinates] : river.geometry.coordinates;
    for (const line of lines) {
      for (let k = 1; k < line.length; k++) {
        const [lon0, lat0] = line[k - 1]!;
        const [lon1, lat1] = line[k]!;
        if (Math.abs(lon1! - lon0!) > 180) continue;
        const x0 = Math.floor(((lon0! + 180) / 360) * w);
        const y0 = Math.floor(((90 - lat0!) / 180) * h);
        const x1 = Math.floor(((lon1! + 180) / 360) * w);
        const y1 = Math.floor(((90 - lat1!) / 180) * h);
        const steps = Math.max(1, Math.abs(x1 - x0), Math.abs(y1 - y0));
        let px = x0;
        let py = y0;
        markRiver(px, py, weight);
        for (let s = 1; s <= steps; s++) {
          const nx = Math.round(x0 + ((x1 - x0) * s) / steps);
          const ny = Math.round(y0 + ((y1 - y0) * s) / steps);
          if (nx !== px && ny !== py) {
            // Supercover: fill orthogonal bridge so diagonal moves pay the river barrier.
            markRiver(nx, py, weight);
            markRiver(px, ny, weight);
          }
          markRiver(nx, ny, weight);
          px = nx;
          py = ny;
        }
      }
    }
  }

  const packed = new Uint8Array(total);
  for (let i = 0; i < total; i++) packed[i] = Math.min(255, Math.round(barrier[i]! * BARRIER_SCALE));
  return packed;
}

/** Fast flat typed-array binary min-heap keyed by float32 distance, storing cell indices. */
class CellHeap {
  private cells: Int32Array;
  private keys: Float32Array;
  size = 0;

  constructor(capacity = 65536) {
    this.cells = new Int32Array(capacity);
    this.keys = new Float32Array(capacity);
  }

  private grow() {
    const next = this.cells.length * 2;
    const nc = new Int32Array(next);
    const nk = new Float32Array(next);
    nc.set(this.cells);
    nk.set(this.keys);
    this.cells = nc;
    this.keys = nk;
  }

  push(cell: number, key: number) {
    if (this.size >= this.cells.length) this.grow();
    let i = this.size++;
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (this.keys[up]! <= key) break;
      this.cells[i] = this.cells[up]!;
      this.keys[i] = this.keys[up]!;
      i = up;
    }
    this.cells[i] = cell;
    this.keys[i] = key;
  }

  popCell(): number {
    const top = this.cells[0]!;
    const n = --this.size;
    if (n > 0) {
      const lastCell = this.cells[n]!;
      const lastKey = this.keys[n]!;
      let i = 0;
      while (true) {
        const l = 2 * i + 1;
        if (l >= n) break;
        const r = l + 1;
        const m = r < n && this.keys[r]! < this.keys[l]! ? r : l;
        if (this.keys[m]! >= lastKey) break;
        this.cells[i] = this.cells[m]!;
        this.keys[i] = this.keys[m]!;
        i = m;
      }
      this.cells[i] = lastCell;
      this.keys[i] = lastKey;
    }
    return top;
  }
}

/**
 * Multi-source terrain-weighted Dijkstra over `editable === 1` land cells, seeded from every locked land cell
 * bordering the editable zone. Returns `newOwner` (same length as `origOwner`, untouched outside `editable`).
 */
export function runWatershedDijkstra(
  w: number,
  h: number,
  origOwner: Int32Array,
  editable: Uint8Array,
  barrier: Uint8Array,
  wrapX = true,
  useOrganicNoise = true,
  pinnedSeeds?: Map<number, number>,
): Int32Array {
  const total = w * h;
  const newOwner = new Int32Array(origOwner);
  const dist = new Float32Array(total).fill(Infinity);
  const heap = new CellHeap(1 << 18);

  const cellLatDeg = (y: number) => 90 - ((y + 0.5) * 180) / h;
  const cellLonDeg = (x: number) => -180 + ((x + 0.5) * 360) / w;
  const dyKm = (180 / h) * KM_PER_DEG;
  const dxKmByRow = new Float32Array(h);
  for (let y = 0; y < h; y++) dxKmByRow[y] = (360 / w) * KM_PER_DEG * Math.max(0.08, Math.cos(cellLatDeg(y) * RAD));

  // Pin any razor-edge seat cells that lie inside `editable` so they stay strictly inside their county.
  if (pinnedSeeds) {
    for (const [cell, owner] of pinnedSeeds) {
      newOwner[cell] = owner;
      dist[cell] = 0;
      heap.push(cell, 0);
    }
  }

  // Seed every locked land cell adjacent (4-connected) to an editable cell.
  for (let y = 0; y < h; y++) {
    const row = y * w;
    for (let x = 0; x < w; x++) {
      const i = row + x;
      if (editable[i] !== 0 || origOwner[i]! < 0) continue;
      const xl = x > 0 ? x - 1 : wrapX ? w - 1 : -1;
      const xr = x + 1 < w ? x + 1 : wrapX ? 0 : -1;
      const touches =
        (xl >= 0 && editable[row + xl] === 1) ||
        (xr >= 0 && editable[row + xr] === 1) ||
        (y > 0 && editable[(y - 1) * w + x] === 1) ||
        (y + 1 < h && editable[(y + 1) * w + x] === 1);
      if (touches) {
        dist[i] = 0;
        heap.push(i, 0);
      }
    }
  }

  const dirs: [number, number][] = [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [1, 1],
    [-1, 1],
    [1, -1],
    [-1, -1],
  ];

  while (heap.size > 0) {
    const u = heap.popCell();
    const du = dist[u]!;
    const owner = newOwner[u]!;
    const ux = u % w;
    const uy = (u - ux) / w;
    const dxKm = dxKmByRow[uy]!;

    for (const [ox, oy] of dirs) {
      const ny = uy + oy;
      if (ny < 0 || ny >= h) continue;
      let nx = ux + ox;
      if (nx < 0) {
        if (!wrapX) continue;
        nx = w - 1;
      } else if (nx >= w) {
        if (!wrapX) continue;
        nx = 0;
      }
      const v = ny * w + nx;
      if (editable[v] !== 1 || origOwner[v]! < 0) continue;
      // Diagonal steps require both orthogonal bridge cells to be land (no jumping across water) and pay any river/ridge between them.
      let bar = barrier[v]! / BARRIER_SCALE;
      let stepKm: number;
      if (ox !== 0 && oy !== 0) {
        const b1 = uy * w + nx;
        const b2 = ny * w + ux;
        if (origOwner[b1]! < 0 || origOwner[b2]! < 0) continue;
        const diagBar = 0.5 * (barrier[b1]! + barrier[b2]!) / BARRIER_SCALE;
        if (diagBar > bar) bar = diagBar;
        stepKm = Math.hypot(dxKm, dyKm);
      } else {
        stepKm = ox !== 0 ? dxKm : dyKm;
      }
      const base = useOrganicNoise ? organicFactor(cellLonDeg(nx), cellLatDeg(ny), bar) : 1.0;
      const nd = du + stepKm * (base + bar);
      if (nd < dist[v]!) {
        dist[v] = nd;
        newOwner[v] = owner;
        heap.push(v, nd);
      }
    }
  }

  return newOwner;
}

/** Ramer-Douglas-Peucker simplification (degrees) on an open polyline, keeping endpoints fixed. */
function simplifyLine(pts: [number, number][], tol: number): [number, number][] {
  if (pts.length <= 2) return pts;
  const keep = new Uint8Array(pts.length);
  keep[0] = 1;
  keep[pts.length - 1] = 1;
  const stack: [number, number][] = [[0, pts.length - 1]];
  while (stack.length > 0) {
    const [a, b] = stack.pop()!;
    const [ax, ay] = pts[a]!;
    const [bx, by] = pts[b]!;
    const [dx, dy] = [bx - ax, by - ay];
    const len2 = dx * dx + dy * dy;
    let best = -1;
    let maxD2 = tol * tol;
    for (let i = a + 1; i < b; i++) {
      const [px, py] = pts[i]!;
      const t = len2 > 0 ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / len2)) : 0;
      const ex = ax + t * dx - px;
      const ey = ay + t * dy - py;
      const d2 = ex * ex + ey * ey;
      if (d2 > maxD2) {
        maxD2 = d2;
        best = i;
      }
    }
    if (best >= 0) {
      keep[best] = 1;
      stack.push([a, best], [best, b]);
    }
  }
  const out: [number, number][] = [];
  for (let i = 0; i < pts.length; i++) if (keep[i]) out.push(pts[i]!);
  return out;
}

/**
 * Extracts shared-arc vector polygons for every label inside `editable === 1` (`newOwner >= 0`) and for the exact
 * editable mask `E` (`label === -1` outside). Interior arcs between two different counties are Laplacian-smoothed so
 * there are no grid staircases while shared borders stay bit-for-bit identical between neighbors and along `∂E`.
 */
export function extractEditablePolygons(
  w: number,
  h: number,
  editable: Uint8Array,
  newOwner: Int32Array,
  smoothPasses = 6,
): { mask: MultiPolygon; byCounty: Map<number, MultiPolygon> } {
  const labelOf = (x: number, y: number): number => {
    if (x < 0 || x >= w || y < 0 || y >= h) return -1;
    const i = y * w + x;
    return editable[i] === 1 ? newOwner[i]! : -1;
  };
  const W1 = w + 1;
  const vKey = (ix: number, iy: number) => iy * W1 + ix;
  const toLonLat = (ix: number, iy: number): [number, number] => [-180 + (ix * 360) / w, 90 - (iy * 180) / h];

  // Directed half-edges: each grid edge separating two different labels (at least one inside E) is stored twice,
  // once for each side (with `right` being the label on its right in screen/grid coords, i.e., clockwise around `right`).
  // Directions: 0=E (+x), 1=S (+y), 2=W (-x), 3=N (-y).
  interface HalfEdge {
    u: number;
    v: number;
    dir: number;
    right: number;
    left: number;
  }
  // Undirected canonical grid edges keyed by `u -> v` with canonical orientation.
  const outByVertex = new Map<number, HalfEdge[]>();
  const addHalf = (u: number, v: number, dir: number, right: number, left: number) => {
    const list = outByVertex.get(u);
    const e: HalfEdge = { u, v, dir, right, left };
    if (list) list.push(e);
    else outByVertex.set(u, [e]);
  };
  const emitPair = (u: number, v: number, dir: number, right: number, left: number) => {
    addHalf(u, v, dir, right, left);
    addHalf(v, u, (dir + 2) & 3, left, right);
  };

  for (let y = 0; y < h; y++) {
    const row = y * w;
    for (let x = 0; x < w; x++) {
      if (editable[row + x] !== 1) continue;
      const L = newOwner[row + x]!;
      // North edge (x, y) -> (x+1, y): right=L (south), left=north neighbor.
      const nL = labelOf(x, y - 1);
      if (nL !== L && (nL === -1 || L < nL)) emitPair(vKey(x, y), vKey(x + 1, y), 0, L, nL);
      // South edge (x+1, y+1) -> (x, y+1): right=L (north), left=south neighbor.
      const sL = labelOf(x, y + 1);
      if (sL !== L && (sL === -1 || L < sL)) emitPair(vKey(x + 1, y + 1), vKey(x, y + 1), 2, L, sL);
      // West edge (x, y+1) -> (x, y): right=L (east), left=west neighbor.
      const wL = labelOf(x - 1, y);
      if (wL !== L && (wL === -1 || L < wL)) emitPair(vKey(x, y + 1), vKey(x, y), 3, L, wL);
      // East edge (x+1, y) -> (x+1, y+1): right=L (west), left=east neighbor.
      const eL = labelOf(x + 1, y);
      if (eL !== L && (eL === -1 || L < eL)) emitPair(vKey(x + 1, y), vKey(x + 1, y + 1), 1, L, eL);
    }
  }

  // Classify nodes: a vertex is a junction node if degree != 2 (i.e. != 2 outgoing half-edges) or lies on grid border.
  const isNode = new Set<number>();
  for (const [vk, list] of outByVertex) {
    const ix = vk % W1;
    const iy = (vk - ix) / W1;
    if (list.length !== 2 || ix === 0 || ix === w || iy === 0 || iy === h) isNode.add(vk);
  }

  // Walk canonical undirected chains (arcs) between nodes (or closed loops with no nodes).
  // Use canonical direction: `right > left` (so for boundary arcs, right >= 0, left === -1; for interior, right > left >= 0).
  interface Arc {
    id: number;
    startNode: number;
    endNode: number;
    startDir: number;
    endDir: number;
    right: number;
    left: number;
    pts: [number, number][];
    isBoundary: boolean;
  }
  const arcs: Arc[] = [];
  const usedHalf = new Set<HalfEdge>();

  const traceChain = (first: HalfEdge) => {
    const verts: number[] = [first.u, first.v];
    let cur = first;
    usedHalf.add(cur);
    let endDir = cur.dir;
    while (!isNode.has(cur.v) && cur.v !== first.u) {
      const nexts = outByVertex.get(cur.v)!;
      const next = nexts.find((e) => e.right === cur.right && e.left === cur.left && e.v !== cur.u)!;
      usedHalf.add(next);
      verts.push(next.v);
      endDir = next.dir;
      cur = next;
    }
    const pts = verts.map((vk) => {
      const ix = vk % W1;
      const iy = (vk - ix) / W1;
      return toLonLat(ix, iy);
    });
    arcs.push({
      id: arcs.length,
      startNode: first.u,
      endNode: cur.v,
      startDir: first.dir,
      endDir,
      right: first.right,
      left: first.left,
      pts,
      isBoundary: first.left === -1 || first.right === -1,
    });
  };

  // Trace all chains starting at junction nodes first.
  for (const vk of isNode) {
    for (const e of outByVertex.get(vk)!) {
      if (e.right > e.left && !usedHalf.has(e)) traceChain(e);
    }
  }
  // Then trace any closed loops that contain no junction nodes.
  for (const list of outByVertex.values()) {
    for (const e of list) {
      if (e.right > e.left && !usedHalf.has(e)) traceChain(e);
    }
  }

  // Smooth interior arcs (shared once by both counties on either side!) and relax interior 3-way junctions gently.
  const boundaryNodes = new Set<number>();
  for (const arc of arcs) {
    if (arc.isBoundary) {
      boundaryNodes.add(arc.startNode);
      boundaryNodes.add(arc.endNode);
    }
  }
  const interiorJunctions = new Map<number, { arc: Arc; atStart: boolean }[]>();
  for (const arc of arcs) {
    if (arc.isBoundary) continue;
    if (arc.startNode !== arc.endNode) {
      if (!boundaryNodes.has(arc.startNode)) {
        const list = interiorJunctions.get(arc.startNode) ?? [];
        list.push({ arc, atStart: true });
        interiorJunctions.set(arc.startNode, list);
      }
      if (!boundaryNodes.has(arc.endNode)) {
        const list = interiorJunctions.get(arc.endNode) ?? [];
        list.push({ arc, atStart: false });
        interiorJunctions.set(arc.endNode, list);
      }
    }
  }

  // Pin vertices on the grid boundary (lon ±180, lat ±90) as well.
  const isPinnedNode = (vk: number) => {
    if (boundaryNodes.has(vk)) return true;
    const ix = vk % W1;
    const iy = (vk - ix) / W1;
    return ix === 0 || ix === w || iy === 0 || iy === h;
  };

  for (let pass = 0; pass < smoothPasses; pass++) {
    for (const arc of arcs) {
      if (arc.isBoundary) continue;
      const pts = arc.pts;
      const n = pts.length;
      if (n <= 2) continue;
      const closed = arc.startNode === arc.endNode && !isNode.has(arc.startNode);
      const prev = pts.map(([x, y]): [number, number] => [x, y]);
      if (closed) {
        const m = n - 1;
        for (let i = 0; i < m; i++) {
          const a = prev[(i + m - 1) % m]!;
          const p = prev[i]!;
          const b = prev[(i + 1) % m]!;
          pts[i] = [0.25 * a[0] + 0.5 * p[0] + 0.25 * b[0], 0.25 * a[1] + 0.5 * p[1] + 0.25 * b[1]];
        }
        pts[m] = [pts[0]![0], pts[0]![1]];
      } else {
        for (let i = 1; i < n - 1; i++) {
          const a = prev[i - 1]!;
          const p = prev[i]!;
          const b = prev[i + 1]!;
          pts[i] = [0.25 * a[0] + 0.5 * p[0] + 0.25 * b[0], 0.25 * a[1] + 0.5 * p[1] + 0.25 * b[1]];
        }
      }
    }
    // Relax interior junctions (strictly inside E) gently for the first half of passes.
    if (pass < Math.floor(smoothPasses / 2)) {
      for (const [vk, refs] of interiorJunctions) {
        if (isPinnedNode(vk) || refs.length < 3) continue;
        let sx = 0;
        let sy = 0;
        let curX = 0;
        let curY = 0;
        for (const { arc, atStart } of refs) {
          const cur = atStart ? arc.pts[0]! : arc.pts[arc.pts.length - 1]!;
          const nb = atStart ? arc.pts[1]! : arc.pts[arc.pts.length - 2]!;
          curX = cur[0];
          curY = cur[1];
          sx += nb[0];
          sy += nb[1];
        }
        const nx = 0.5 * curX + 0.5 * (sx / refs.length);
        const ny = 0.5 * curY + 0.5 * (sy / refs.length);
        for (const { arc, atStart } of refs) {
          if (atStart) arc.pts[0] = [nx, ny];
          else arc.pts[arc.pts.length - 1] = [nx, ny];
        }
      }
    }
  }

  // Collapse collinear points on boundary arcs (keeping exact grid geometry!) and gently simplify interior arcs.
  for (const arc of arcs) {
    if (arc.isBoundary) {
      const pts = arc.pts;
      if (pts.length > 2) {
        const out: [number, number][] = [pts[0]!];
        for (let i = 1; i < pts.length - 1; i++) {
          const a = out[out.length - 1]!;
          const b = pts[i]!;
          const c = pts[i + 1]!;
          if ((a[0] === b[0] && b[0] === c[0]) || (a[1] === b[1] && b[1] === c[1])) continue;
          out.push(b);
        }
        out.push(pts[pts.length - 1]!);
        arc.pts = out;
      }
    } else if (arc.pts.length > 3) {
      const closed = arc.startNode === arc.endNode && !isNode.has(arc.startNode);
      if (!closed) arc.pts = simplifyLine(arc.pts, 0.002);
    }
  }

  // Assemble closed rings for a given label (or for the mask = union of all labels >= 0, i.e., boundary arcs only!).
  interface DirectedArc {
    arc: Arc;
    forward: boolean;
    startNode: number;
    endNode: number;
    startDir: number;
    endDir: number;
  }

  const buildMultiPolygon = (dirArcs: DirectedArc[]): MultiPolygon => {
    const byStart = new Map<number, DirectedArc[]>();
    for (const da of dirArcs) {
      const list = byStart.get(da.startNode);
      if (list) list.push(da);
      else byStart.set(da.startNode, [da]);
    }
    const used = new Set<DirectedArc>();
    const rings: Position[][] = [];
    for (const first of dirArcs) {
      if (used.has(first)) continue;
      const ring: Position[] = [];
      let cur: DirectedArc | undefined = first;
      while (cur && !used.has(cur)) {
        used.add(cur);
        const pts = cur.forward ? cur.arc.pts : cur.arc.pts.slice().reverse();
        if (ring.length === 0) ring.push(...pts);
        else ring.push(...pts.slice(1));
        if (cur.endNode === first.startNode && cur.endNode === cur.startNode && cur === first) break;
        const allOut: DirectedArc[] = byStart.get(cur.endNode) ?? [];
        if (allOut.length === 0) break;
        // Sharpest right turn in screen/grid coords (keeps interior on the right): order (endDir+1)%4, endDir, (endDir+3)%4, (endDir+2)%4.
        const pref = [(cur.endDir + 1) & 3, cur.endDir, (cur.endDir + 3) & 3, (cur.endDir + 2) & 3];
        const ranked: DirectedArc[] = allOut.slice().sort((a, b) => pref.indexOf(a.startDir) - pref.indexOf(b.startDir));
        const next: DirectedArc | undefined = ranked.find((e) => !used.has(e) || e === first);
        if (!next || next === first) break;
        cur = next;
      }
      // Close ring if needed
      if (ring.length >= 3) {
        const a = ring[0]!;
        const b = ring[ring.length - 1]!;
        if (a[0] !== b[0] || a[1] !== b[1]) ring.push([a[0]!, a[1]!]);
        if (ring.length >= 4) rings.push(ring);
      }
    }
    // Grid y grows south while lat grows north, so walking clockwise around the interior in grid coords
    // (East -> South -> West -> North) is clockwise in lon/lat (negative shoelace area for outer rings, positive for holes).
    const signedArea = (r: Position[]) => {
      let s = 0;
      for (let i = 0; i < r.length - 1; i++) s += r[i]![0]! * r[i + 1]![1]! - r[i + 1]![0]! * r[i]![1]!;
      return s * 0.5;
    };
    const outers: { ring: Position[]; area: number; holes: Position[][] }[] = [];
    const holes: Position[][] = [];
    for (const r of rings) {
      const a = signedArea(r);
      if (Math.abs(a) < 1e-10) continue;
      if (a < 0) outers.push({ ring: r.slice().reverse(), area: -a, holes: [] });
      else holes.push(r.slice().reverse());
    }
    outers.sort((a, b) => a.area - b.area);
    for (const hole of holes) {
      // Use a strictly interior point of the hole (never a boundary vertex, which could touch the outer ring!).
      const probe = interiorPoint([hole]);
      const host = outers.find((o) => containsPoint({ type: "Polygon", coordinates: [o.ring] }, probe));
      if (host) host.holes.push(hole);
    }
    return { type: "MultiPolygon", coordinates: outers.map((o) => [o.ring, ...o.holes]) };
  };

  // Group directed arcs per county label, and boundary-only arcs for mask E.
  const countyArcs = new Map<number, DirectedArc[]>();
  const maskArcs: DirectedArc[] = [];
  const pushDir = (map: Map<number, DirectedArc[]>, label: number, da: DirectedArc) => {
    const list = map.get(label);
    if (list) list.push(da);
    else map.set(label, [da]);
  };
  for (const arc of arcs) {
    if (arc.right >= 0) {
      const da: DirectedArc = {
        arc,
        forward: true,
        startNode: arc.startNode,
        endNode: arc.endNode,
        startDir: arc.startDir,
        endDir: arc.endDir,
      };
      pushDir(countyArcs, arc.right, da);
      if (arc.left === -1) maskArcs.push(da);
    }
    if (arc.left >= 0) {
      const da: DirectedArc = {
        arc,
        forward: false,
        startNode: arc.endNode,
        endNode: arc.startNode,
        startDir: (arc.endDir + 2) & 3,
        endDir: (arc.startDir + 2) & 3,
      };
      pushDir(countyArcs, arc.left, da);
      if (arc.right === -1) maskArcs.push(da);
    }
  }

  const byCounty = new Map<number, MultiPolygon>();
  for (const [label, list] of countyArcs) {
    const mp = buildMultiPolygon(list);
    if (mp.coordinates.length > 0) byCounty.set(label, mp);
  }
  const mask = buildMultiPolygon(maskArcs);
  return { mask, byCounty };
}

const arcsOf = (g: GeometryObject) => ("arcs" in g ? (g.arcs as number[][] | number[][][]).flat(2) : []).map((a) => (a < 0 ? ~a : a));

/**
 * Recuts every modern ruled county border (and straight Voronoi cut) in `parts` along rivers, ridges, wadis and
 * desert edges. Counties outside the editable corridors are returned untouched.
 */
export async function recutRuledBorders(
  parts: Part[],
  heights: Grid,
  rivers: readonly RiverFeature[],
  seats: Map<string, [number, number][]>,
  realms: Map<string, string>,
  barrierOverride?: Uint8Array,
): Promise<{ parts: Part[]; strays: Stray[]; ruledRuns: number; touchedCounties: number; changedCells: number }> {
  const t0 = performance.now();
  // Map each unique county id to an integer 0..N-1.
  const countyIds: string[] = [];
  const countyIndex = new Map<string, number>();
  const countyRegion = new Map<string, string>();
  for (const p of parts) {
    if (!countyIndex.has(p.properties.id)) {
      countyIndex.set(p.properties.id, countyIds.length);
      countyIds.push(p.properties.id);
      countyRegion.set(p.properties.id, p.properties.region);
    }
  }

  // Build unquantized topology of parts (dissolved per county id so internal part seams aren't mistaken for borders).
  const topoOut = await mapshaper.applyCommands(
    "-i parts.json snap -dissolve2 id copy-fields=region -o format=topojson no-quantization out.json",
    { "parts.json": { type: "FeatureCollection", features: parts } },
  );
  const topo = JSON.parse(String(topoOut["out.json"])) as Topology;
  const geoms = (Object.values(topo.objects)[0] as GeometryCollection<{ id: string; region: string }>).geometries.filter((g) => g.type);

  const geomId = (g: GeometryObject) => (g.properties as { id: string; region: string }).id;
  // Map each arc to its owning county ids.
  const arcOwners = new Map<number, Set<string>>();
  for (const g of geoms) {
    const id = geomId(g);
    for (const a of new Set(arcsOf(g))) {
      const set = arcOwners.get(a) ?? new Set<string>();
      set.add(id);
      arcOwners.set(a, set);
    }
  }

  // Classify every shared arc's ruled runs and non-ruled runs, and classify every arc endpoint junction.
  const ptKey = (p: Position) => `${p[0]!.toFixed(5)},${p[1]!.toFixed(5)}`;
  const junctionLocked = new Map<string, boolean>();
  const markJunction = (p: Position, locked: boolean) => {
    const k = ptKey(p);
    junctionLocked.set(k, (junctionLocked.get(k) ?? false) || locked);
  };

  interface RunInfo {
    pts: Position[];
    lenKm: number;
    startKey: string;
    endKey: string;
  }
  const ruledRuns: RunInfo[] = [];
  const naturalRuns: Position[][] = [];

  for (const [arcIdx, owners] of arcOwners) {
    const pts = topo.arcs[arcIdx]!;
    if (pts.length < 2) continue;
    if (owners.size !== 2) {
      // Coastline or outer seam: both endpoints are locked (coastal junctions stay pinned so coastlines never drift).
      markJunction(pts[0]!, true);
      markJunction(pts[pts.length - 1]!, true);
      continue;
    }
    const runs = findRuledRuns(pts);
    if (runs.length === 0) {
      markJunction(pts[0]!, true);
      markJunction(pts[pts.length - 1]!, true);
      naturalRuns.push(pts);
      continue;
    }
    // Check whether start/end of the arc are covered by a ruled run or natural.
    const startRuled = runs[0]![0] === 0;
    const endRuled = runs[runs.length - 1]![1] === pts.length - 1;
    markJunction(pts[0]!, !startRuled);
    markJunction(pts[pts.length - 1]!, !endRuled);

    let cursor = 0;
    for (const [i, j, lenKm] of runs) {
      if (i > cursor) {
        naturalRuns.push(pts.slice(cursor, i + 1));
        markJunction(pts[i]!, true);
      }
      if (j < pts.length - 1) markJunction(pts[j]!, true);
      ruledRuns.push({
        pts: pts.slice(i, j + 1),
        lenKm,
        startKey: ptKey(pts[i]!),
        endKey: ptKey(pts[j]!),
      });
      cursor = j;
    }
    if (cursor < pts.length - 1) naturalRuns.push(pts.slice(cursor));
  }

  if (ruledRuns.length === 0) {
    return { parts, strays: [], ruledRuns: 0, touchedCounties: 0, changedCells: 0 };
  }

  // Rasterize all counties onto the elevation grid.
  const { w, h } = heights;
  const shapesByCounty: Shape[] = geoms.map((g) => (feature(topo, g) as Part).geometry);
  const geomCountyIdx = geoms.map((g) => countyIndex.get(geomId(g))!);
  const rawOwner = rasterize(heights, shapesByCounty);
  const origOwner = new Int32Array(w * h).fill(-1);
  for (let i = 0; i < rawOwner.length; i++) {
    const gi = rawOwner[i]!;
    if (gi >= 0) origOwner[i] = geomCountyIdx[gi]!;
  }

  // Helper to stamp a geodesic disk around [lon, lat] of radius rKm onto a grid.
  const lonToX = (lon: number) => Math.floor(((lon + 180) / 360) * w);
  const latToY = (lat: number) => Math.floor(((90 - lat) / 180) * h);
  const stampDisk = (lon: number, lat: number, rKm: number, fn: (idx: number) => void) => {
    if (rKm <= 0) return;
    const dLat = rKm / KM_PER_DEG;
    const dLon = dLat / Math.max(0.12, Math.cos(lat * RAD));
    const y0 = Math.max(0, latToY(lat + dLat));
    const y1 = Math.min(h - 1, latToY(lat - dLat));
    const xMin = lonToX(lon - dLon);
    const xMax = lonToX(lon + dLon);
    const r2 = rKm * rKm;
    const cosLat = Math.max(0.12, Math.cos(lat * RAD));
    for (let y = y0; y <= y1; y++) {
      const cy = 90 - ((y + 0.5) * 180) / h;
      const dy = (cy - lat) * KM_PER_DEG;
      const dy2 = dy * dy;
      if (dy2 > r2) continue;
      const row = y * w;
      for (let x = xMin; x <= xMax; x++) {
        const wx = ((x % w) + w) % w;
        const cx = -180 + ((wx + 0.5) * 360) / w;
        let dl = cx - lon;
        if (dl > 180) dl -= 360;
        else if (dl < -180) dl += 360;
        const dx = dl * cosLat * KM_PER_DEG;
        if (dx * dx + dy2 <= r2) fn(row + wx);
      }
    }
  };

  // Build editable corridor mask around every ruled run.
  const editable = new Uint8Array(w * h);
  const lockedEndpoints: Position[] = [];
  for (const run of ruledRuns) {
    const rMax = Math.max(CORRIDOR_MIN_KM, Math.min(CORRIDOR_MAX_KM, run.lenKm * CORRIDOR_SHARE));
    const startLocked = junctionLocked.get(run.startKey) ?? true;
    const endLocked = junctionLocked.get(run.endKey) ?? true;
    if (startLocked) lockedEndpoints.push(run.pts[0]!);
    if (endLocked) lockedEndpoints.push(run.pts[run.pts.length - 1]!);
    const taperKm = Math.min(TAPER_MAX_KM, run.lenKm * 0.35);

    // Cumulative arc distance along the run.
    const cum: number[] = [0];
    for (let k = 1; k < run.pts.length; k++) cum.push(cum[k - 1]! + distKm(run.pts[k - 1]!, run.pts[k]!));
    const totalLen = cum[cum.length - 1]!;

    for (let k = 1; k < run.pts.length; k++) {
      const a = run.pts[k - 1]!;
      const b = run.pts[k]!;
      const segLen = cum[k]! - cum[k - 1]!;
      const steps = Math.max(1, Math.ceil(segLen / 6));
      for (let s = 0; s <= steps; s++) {
        const f = s / steps;
        const dFromStart = cum[k - 1]! + f * segLen;
        const dFromEnd = totalLen - dFromStart;
        let r = rMax;
        if (startLocked && dFromStart < taperKm) r = Math.min(r, rMax * (dFromStart / taperKm));
        if (endLocked && dFromEnd < taperKm) r = Math.min(r, rMax * (dFromEnd / taperKm));
        if (r < 4) continue;
        const lon = a[0]! + (b[0]! - a[0]!) * f;
        const lat = a[1]! + (b[1]! - a[1]!) * f;
        // Modulate corridor width gently along the run so locked corridor walls aren't parallel to the ruled line.
        const wobble = 0.72 + 0.56 * valueNoise(lon * 0.35 + 3.1, lat * 0.35 - 9.4);
        stampDisk(lon, lat, r * wobble, (idx) => {
          if (origOwner[idx]! >= 0) editable[idx] = 1;
        });
      }
    }
  }

  // Safety lock 1: keep non-ruled natural borders locked (except within 10 km of a locked ruled endpoint so tapers meet cleanly).
  const nearLockedEnd = (lon: number, lat: number) =>
    lockedEndpoints.some((p) => Math.abs(p[1]! - lat) < 0.25 && distKm(p, [lon, lat]) < 10);
  for (const run of naturalRuns) {
    for (let k = 1; k < run.length; k++) {
      const a = run[k - 1]!;
      const b = run[k]!;
      const segLen = distKm(a, b);
      const steps = Math.max(1, Math.ceil(segLen / 5));
      for (let s = 0; s <= steps; s++) {
        const f = s / steps;
        const lon = a[0]! + (b[0]! - a[0]!) * f;
        const lat = a[1]! + (b[1]! - a[1]!) * f;
        if (nearLockedEnd(lon, lat)) continue;
        stampDisk(lon, lat, NATURAL_LOCK_KM, (idx) => {
          editable[idx] = 0;
        });
      }
    }
  }

  // Safety lock 2: keep every county's seat, harbor and landmarks untouched!
  // Collect all places so we know when two different counties have places very close together (e.g. Hukou Falls on
  // opposite banks of the Yellow River): those must stay strictly locked (`editable = 0`) so the exact vector border
  // between them never moves. Otherwise, if a place sits right on a ruled border inside `editable`, pin its editable
  // 3x3 neighborhood to its true county so the recut curve wraps cleanly around it with margin.
  const allPlaces: { ci: number; lon: number; lat: number }[] = [];
  for (const [id, places] of seats) {
    const ci = countyIndex.get(id);
    if (ci === undefined) continue;
    for (const [lon, lat] of places) allPlaces.push({ ci, lon, lat });
  }
  const nearOtherCountyPlace = (ci: number, lon: number, lat: number, km: number) =>
    allPlaces.some((p) => p.ci !== ci && Math.abs(p.lat - lat) < 0.25 && distKm([p.lon, p.lat], [lon, lat]) < km);

  const pinnedSeeds = new Map<number, number>();
  for (const { ci, lon, lat } of allPlaces) {
    const sx = ((lonToX(lon) % w) + w) % w;
    const sy = Math.max(0, Math.min(h - 1, latToY(lat)));
    const sc = sy * w + sx;
    let touchesOtherCounty = false;
    for (let dy = -1; dy <= 1 && !touchesOtherCounty; dy++) {
      const ny = sy + dy;
      if (ny < 0 || ny >= h) continue;
      for (let dx = -1; dx <= 1; dx++) {
        const nb = origOwner[ny * w + ((sx + dx + w) % w)]!;
        if (nb >= 0 && nb !== ci) {
          touchesOtherCounty = true;
          break;
        }
      }
    }
    if (editable[sc] === 1 && touchesOtherCounty && !nearOtherCountyPlace(ci, lon, lat, 12)) {
      for (let dy = -1; dy <= 1; dy++) {
        const ny = sy + dy;
        if (ny < 0 || ny >= h) continue;
        for (let dx = -1; dx <= 1; dx++) {
          const nc = ny * w + ((sx + dx + w) % w);
          if (origOwner[nc]! < 0 || editable[nc] !== 1) continue;
          pinnedSeeds.set(nc, ci);
        }
      }
      stampDisk(lon, lat, PLACE_OWN_LOCK_KM, (idx) => {
        if (origOwner[idx] === ci && !pinnedSeeds.has(idx)) editable[idx] = 0;
      });
    } else {
      stampDisk(lon, lat, PLACE_OWN_LOCK_KM, (idx) => {
        if (origOwner[idx] === ci && !pinnedSeeds.has(idx)) editable[idx] = 0;
      });
      stampDisk(lon, lat, PLACE_ALL_LOCK_KM, (idx) => {
        if (!pinnedSeeds.has(idx)) editable[idx] = 0;
      });
      if (!pinnedSeeds.has(sc)) editable[sc] = 0;
    }
  }

  // Safety lock 3: guarantee every county that exists on the grid keeps at least one locked core cell.
  const hasLocked = new Uint8Array(countyIds.length);
  const hasAny = new Uint8Array(countyIds.length);
  for (let i = 0; i < origOwner.length; i++) {
    const c = origOwner[i]!;
    if (c < 0) continue;
    hasAny[c] = 1;
    if (editable[i] === 0) hasLocked[c] = 1;
  }
  for (let gi = 0; gi < geoms.length; gi++) {
    const ci = geomCountyIdx[gi]!;
    if (!hasAny[ci] || hasLocked[ci]) continue;
    const at = interiorPoint(polygonsOf(shapesByCounty[gi]!)[0]!);
    stampDisk(at[0], at[1], 12, (idx) => {
      if (origOwner[idx] === ci) editable[idx] = 0;
    });
  }

  // Build terrain barrier grid and run multi-source watershed Dijkstra.
  const barrier = barrierOverride ?? (await buildTerrainBarrier(heights, rivers));
  const newOwner = runWatershedDijkstra(w, h, origOwner, editable, barrier, true, true, pinnedSeeds);

  // Measure changes and prune editable components where no cell actually changed county (saves vector work!).
  let changedCells = 0;
  const touchedCounties = new Set<number>();
  for (let i = 0; i < origOwner.length; i++) {
    if (editable[i] !== 1) continue;
    if (newOwner[i] !== origOwner[i]) {
      changedCells++;
      if (origOwner[i]! >= 0) touchedCounties.add(origOwner[i]!);
      if (newOwner[i]! >= 0) touchedCounties.add(newOwner[i]!);
    }
  }
  if (changedCells === 0) {
    return { parts, strays: [], ruledRuns: ruledRuns.length, touchedCounties: 0, changedCells: 0 };
  }
  // Also include every county that has any pixel inside `editable` (even if its pixel didn't flip) so erase+merge is exact.
  for (let i = 0; i < origOwner.length; i++) {
    if (editable[i] === 1) {
      if (origOwner[i]! >= 0) touchedCounties.add(origOwner[i]!);
      if (newOwner[i]! >= 0) touchedCounties.add(newOwner[i]!);
    }
  }

  // Extract smooth shared-arc vector polygons for `editable` and exact mask polygon `E`.
  const { mask, byCounty } = extractEditablePolygons(w, h, editable, newOwner, 6);
  const recutFeatures: Part[] = [];
  for (const [ci, geometry] of byCounty) {
    const id = countyIds[ci]!;
    recutFeatures.push({ type: "Feature", properties: { id, region: countyRegion.get(id)! }, geometry });
  }

  // Only pass touched counties through mapshaper erase/clip/merge/dissolve; untouched counties stay bit-for-bit intact!
  const untouched: Part[] = [];
  const touchedOrig: Part[] = [];
  for (let gi = 0; gi < geoms.length; gi++) {
    const ci = geomCountyIdx[gi]!;
    const feat: Part = {
      type: "Feature",
      properties: { id: countyIds[ci]!, region: countyRegion.get(countyIds[ci]!)! },
      geometry: shapesByCounty[gi]!,
    };
    if (touchedCounties.has(ci)) touchedOrig.push(feat);
    else untouched.push(feat);
  }

  const mergedOut = await mapshaper.applyCommands(
    "-i orig.json mask.json recut.json combine-files " +
      "-dissolve2 target=orig + name=outer " +
      "-erase mask target=orig " +
      "-clip outer target=recut " +
      "-merge-layers target=orig,recut name=all force " +
      "-dissolve2 id copy-fields=region target=all " +
      "-o format=geojson target=all out.json",
    {
      "orig.json": { type: "FeatureCollection", features: touchedOrig },
      "mask.json": { type: "FeatureCollection", features: [{ type: "Feature", properties: {}, geometry: mask }] },
      "recut.json": { type: "FeatureCollection", features: recutFeatures },
    },
  );
  const merged = (JSON.parse(String(mergedOut["out.json"])) as FeatureCollection<Shape | null, { id: string; region: string }>).features.filter(
    (f): f is Part => f.geometry !== null,
  );
  // Ensure every touched county still exists (if any tiny county somehow vanished, fall back to its original shape).
  const present = new Set(merged.map((f) => f.properties.id));
  for (const orig of touchedOrig) if (!present.has(orig.properties.id)) merged.push(orig);

  // Clean up any tiny strays created by the recutting (seats and big cross-realm pieces stay protected by dropStrays).
  const allParts = [...untouched, ...merged];
  const cleaned = await dropStrays(allParts, { seats, realms });
  console.log(
    `recut: ${ruledRuns.length} ruled runs across ${touchedCounties.size} counties, ${changedCells} grid cells recut in ${((performance.now() - t0) / 1000).toFixed(1)} s (${cleaned.strays.length} strays tidied)`,
  );
  return {
    parts: cleaned.parts,
    strays: cleaned.strays,
    ruledRuns: ruledRuns.length,
    touchedCounties: touchedCounties.size,
    changedCells,
  };
}
