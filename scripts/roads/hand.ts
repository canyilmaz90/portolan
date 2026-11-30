// Hand courses for the roads Itiner-e lacks: the gaps on the named roads, and the medieval routes that are not
// Roman. A course is a list of towns (data/map/roads-1490.json's `hand`); between two towns the line is the
// cheapest way over the land the terrain export already gives (godot/data/terrain/height.i16.zst), so it follows
// the valleys and avoids the steep slopes rather than cutting straight across the mountains, and it never crosses
// the sea. A sea crossing is drawn straight, as a ferry is.
//
// The cost of a step is its ground length in km times a penalty for the slope (the height change over the map's
// pixels, as scripts/places/ground.ts's grade) and a small one for height, so a valley floor beats a hillside and a
// pass is taken only where the course asks for it (the pass is one of the course's towns). This is the same idea as
// a least-cost path over a DEM in archaeology; the DEM is the one the map draws.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { zstdDecompressSync } from "node:zlib";
import { CoastGrid } from "../map/coast.ts";
import { ROOT } from "../map/paths.ts";
import { HEIGHT, WIDTH, project, simplify, unproject } from "./geo.ts";

const MAP_DIR = join(ROOT, "godot/data/map");
const TERRAIN_DIR = join(ROOT, "godot/data/terrain");
const D = 2;
const HW = WIDTH * D;
const HH = HEIGHT * D;
const RAD = Math.PI / 180;
const EARTH_KM = 6371;
const SCALE = WIDTH / (2 * Math.PI);

/** A step of half a map pixel samples the terrain's own grid once per cell. */
const MIN_STEP = 0.5;
/** The longest routes are walked at a coarser step, so a course across Europe stays under a million cells. */
const MAX_CELLS = 700;
const SLOPE_COST = 250;
const HEIGHT_COST = 0.35;

let field: Int16Array | undefined;
let shore: CoastGrid | undefined;

/** The terrain's heights in metres, one value per half map pixel, the file's per-row differences undone. */
function heights(): Int16Array {
  if (field) return field;
  const raw = zstdDecompressSync(readFileSync(join(TERRAIN_DIR, "height.i16.zst")));
  const all = new Int16Array(raw.buffer, raw.byteOffset, raw.length / 2);
  for (let r = 0; r < HH; r++) {
    const row = r * HW;
    let v = 0;
    for (let c = 0; c < HW; c++) {
      v = ((v + all[row + c]!) << 16) >> 16;
      all[row + c] = Math.max(0, v);
    }
  }
  field = all;
  return all;
}

/** The shore as the map draws it (positive on land, map pixels), the same field scripts/places/ground.ts reads. */
function coast(): CoastGrid {
  if (shore) return shore;
  const bytes = zstdDecompressSync(readFileSync(join(MAP_DIR, "coast.r8.zst")));
  const table = JSON.parse(readFileSync(join(MAP_DIR, "counties.json"), "utf8")) as {
    coast: { width?: number; height?: number; zero: number; stepsPerPixel: number };
  };
  shore = new CoastGrid(
    bytes,
    table.coast.width ?? WIDTH,
    table.coast.height ?? HEIGHT,
    WIDTH,
    HEIGHT,
    table.coast.zero,
    table.coast.stepsPerPixel,
  );
  return shore;
}

const clamp = (v: number, lo: number, hi: number): number => (v < lo ? lo : v > hi ? hi : v);

/** The land's height in metres at a map pixel (bilinear, as ground.ts). */
export function heightAt(x: number, y: number): number {
  const h = heights();
  const fx = clamp(x, 0, WIDTH - 1) * D - 0.5;
  const fy = clamp(y, 0, HEIGHT - 1) * D - 0.5;
  const c = Math.floor(fx);
  const r = Math.floor(fy);
  const tx = fx - c;
  const ty = fy - r;
  const at = (cc: number, rr: number): number =>
    h[clamp(rr, 0, HH - 1) * HW + clamp(cc, 0, HW - 1)]!;
  const top = at(c, r) * (1 - tx) + at(c + 1, r) * tx;
  const bottom = at(c, r + 1) * (1 - tx) + at(c + 1, r + 1) * tx;
  return top * (1 - ty) + bottom * ty;
}

/** Km a map pixel spans east to west and north to south at a latitude, as ground.ts. */
function kmPerPixel(lat: number): [number, number] {
  const k = EARTH_KM / SCALE;
  return [k * Math.cos(lat * RAD), k * Math.cos(0.8 * lat * RAD)];
}

/** The slope in metres a map pixel at a point, as ground.ts's grade. */
function gradeAt(x: number, y: number): number {
  const gx = heightAt(x + 0.5, y) - heightAt(x - 0.5, y);
  const gy = heightAt(x, y + 0.5) - heightAt(x, y - 0.5);
  return Math.hypot(gx, gy);
}

interface Cell {
  x: number;
  y: number;
}

/** The nearest land at or around a point, up to `rings` map pixels away, well inside the shore. */
function onLand(x: number, y: number, rings = 12): Cell {
  const c = coast();
  const step = 0.5;
  for (let r = 0; r <= rings / step; r++) {
    const n = Math.max(1, Math.round((2 * Math.PI * r) / 4));
    for (let k = 0; k < n; k++) {
      const a = (2 * Math.PI * k) / n;
      const px = x + Math.cos(a) * r * step;
      const py = y + Math.sin(a) * r * step;
      if (px < 0 || px >= WIDTH || py < 0 || py >= HEIGHT) continue;
      if (c.signed(px, py) > 1) return { x: px, y: py };
    }
  }
  throw new Error(`no land within ${rings} px of ${x.toFixed(1)}, ${y.toFixed(1)}`);
}

class Heap {
  private ids: number[] = [];
  private keys: number[] = [];
  get size(): number {
    return this.ids.length;
  }
  push(id: number, key: number): void {
    const ids = this.ids;
    const keys = this.keys;
    let i = ids.length;
    ids.push(id);
    keys.push(key);
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (keys[p]! <= key) break;
      ids[i] = ids[p]!;
      keys[i] = keys[p]!;
      i = p;
    }
    ids[i] = id;
    keys[i] = key;
  }
  pop(): number {
    const ids = this.ids;
    const keys = this.keys;
    const top = ids[0]!;
    const lastId = ids.pop()!;
    const lastKey = keys.pop()!;
    if (ids.length > 0) {
      let i = 0;
      const n = ids.length;
      for (;;) {
        const l = 2 * i + 1;
        if (l >= n) break;
        const r = l + 1;
        const c = r < n && keys[r]! < keys[l]! ? r : l;
        if (keys[c]! >= lastKey) break;
        ids[i] = ids[c]!;
        keys[i] = keys[c]!;
        i = c;
      }
      ids[i] = lastId;
      keys[i] = lastKey;
    }
    return top;
  }
}

/**
 * The least-cost line from `a` to `b` in map pixels, over land, following the low and gentle ground. The grid is
 * half a pixel where the route is short and coarser where it is long; the box is the route's own with a margin so a
 * valley detour is possible, and the margin grows if a bay or a lake lies across the direct way.
 */
export function leastCostPath(a: [number, number], b: [number, number]): [number, number][] {
  const start = onLand(a[0], a[1]);
  const end = onLand(b[0], b[1]);
  const diag = Math.hypot(end.x - start.x, end.y - start.y) || 1;
  const step = Math.max(MIN_STEP, Math.min(2, diag / MAX_CELLS));
  const base = Math.max(6, Math.min(80, diag * 0.12));
  let best: { path: [number, number][]; cost: number } | undefined;
  for (const margin of [base, base * 2, base * 4, Math.max(60, base * 4)]) {
    const found = walk(start, end, step, margin);
    if (found && (!best || found.cost < best.cost)) best = found;
  }
  if (best) {
    const path = best.path;
    path[0] = [a[0], a[1]];
    path[path.length - 1] = [b[0], b[1]];
    return smooth(path);
  }
  throw new Error(`no land route from ${a.join(",")} to ${b.join(",")}`);
}

/** One try: the box around start and end with `margin`, sampled at `step`, and Dijkstra over its land. */
function walk(start: Cell, end: Cell, step: number, margin: number): { path: [number, number][]; cost: number } | undefined {
  const x0 = Math.max(0, Math.floor((Math.min(start.x, end.x) - margin) / step) * step);
  const y0 = Math.max(0, Math.floor((Math.min(start.y, end.y) - margin) / step) * step);
  const x1 = Math.min(WIDTH - 1, Math.ceil((Math.max(start.x, end.x) + margin) / step) * step);
  const y1 = Math.min(HEIGHT - 1, Math.ceil((Math.max(start.y, end.y) + margin) / step) * step);
  const cols = Math.floor((x1 - x0) / step) + 1;
  const rows = Math.floor((y1 - y0) / step) + 1;
  const at = (c: number, r: number): number => r * cols + c;

  // The ground of the box: height and land, sampled once.
  const hs = new Float32Array(cols * rows);
  const land = new Uint8Array(cols * rows);
  const cg = coast();
  for (let r = 0; r < rows; r++) {
    const y = y0 + r * step;
    for (let c = 0; c < cols; c++) {
      const x = x0 + c * step;
      const i = at(c, r);
      hs[i] = heightAt(x, y);
      land[i] = cg.signed(x, y) > 0.05 ? 1 : 0;
    }
  }
  const cellOf = (p: Cell): number => at(clamp(Math.round((p.x - x0) / step), 0, cols - 1), clamp(Math.round((p.y - y0) / step), 0, rows - 1));
  const source = cellOf(start);
  const target = cellOf(end);
  if (!land[source] || !land[target]) return undefined;

  const cost = new Float64Array(cols * rows).fill(Infinity);
  const prev = new Int32Array(cols * rows).fill(-1);
  const done = new Uint8Array(cols * rows);
  const heap = new Heap();
  cost[source] = 0;
  heap.push(source, 0);
  const dirs: [number, number][] = [
    [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1],
  ];
  while (heap.size > 0) {
    const i = heap.pop();
    if (done[i]) continue;
    done[i] = 1;
    if (i === target) break;
    const c = i % cols;
    const r = (i - c) / cols;
    const x = x0 + c * step;
    const y = y0 + r * step;
    const [, lat] = unproject(x, y);
    const [kx, ky] = kmPerPixel(lat);
    for (const [dx, dy] of dirs) {
      const nc = c + dx;
      const nr = r + dy;
      if (nc < 0 || nr < 0 || nc >= cols || nr >= rows) continue;
      const ni = at(nc, nr);
      if (!land[ni] || done[ni]) continue;
      if (dx !== 0 && dy !== 0 && (!land[at(c + dx, r)] || !land[at(c, r + dy)])) continue;
      const len = Math.hypot(dx * kx, dy * ky);
      const grade = gradeAt(x0 + nc * step, y0 + nr * step); // metres a map pixel
      const slope = grade / (1000 * Math.max(0.2, (kx + ky) / 2)); // rise over run, m per m
      const nh = hs[ni]!;
      const stepCost = len * (1 + SLOPE_COST * slope * slope + HEIGHT_COST * (nh / 1000) ** 2);
      const next = cost[i]! + stepCost;
      if (next < cost[ni]!) {
        cost[ni] = next;
        prev[ni] = i;
        heap.push(ni, next);
      }
    }
  }
  if (!Number.isFinite(cost[target]!)) return undefined;

  const cells: [number, number][] = [];
  for (let i = target; i !== -1; i = prev[i]!) {
    const c = i % cols;
    const r = (i - c) / cols;
    cells.push([x0 + c * step, y0 + r * step]);
    if (i === source) break;
  }
  cells.reverse();
  return { path: cells, cost: cost[target]! };
}

/** Three-point averaging, two passes: takes the grid's staircase out of the line and lets it curve. */
function smooth(points: [number, number][]): [number, number][] {
  if (points.length < 3) return points;
  const cg = coast();
  let line = points;
  for (let pass = 0; pass < 2; pass++) {
    const out: [number, number][] = [line[0]!];
    for (let i = 1; i < line.length - 1; i++) {
      const a = line[i - 1]!;
      const b = line[i]!;
      const c = line[i + 1]!;
      const p: [number, number] = [0.25 * a[0] + 0.5 * b[0] + 0.25 * c[0], 0.25 * a[1] + 0.5 * b[1] + 0.25 * c[1]];
      out.push(cg.signed(p[0], p[1]) > 0.2 ? p : b);
    }
    out.push(line[line.length - 1]!);
    line = out;
  }
  return line;
}

/** A hand course's line in map pixels: through each town in turn, over the land (or straight, for a ferry). */
export function handPath(via: [number, number][], water = false): [number, number][] {
  if (via.length < 2) throw new Error("a hand course needs two towns");
  if (water) return via.map(([lon, lat]) => project(lon, lat));
  const points: [number, number][] = [];
  for (let i = 1; i < via.length; i++) {
    const leg = simplify(leastCostPath(project(...via[i - 1]!), project(...via[i]!)), 0.25);
    if (points.length > 0) points.pop(); // the shared town, put back by the next leg
    points.push(...leg);
  }
  return points;
}
