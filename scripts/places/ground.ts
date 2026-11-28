// The land the places of 1490 stand on, read from what Godot draws (godot/data/map/ and godot/data/terrain/), for a
// box of the map: each county's land, the shore, the rivers as drawn, the heights and their slope, the woods.
// Every length is in map pixels (Miller cylindrical, 8192 x 4096, as scripts/map/export.ts writes the map).

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { zstdDecompressSync } from "node:zlib";
import sharp from "sharp";
import { ROOT } from "../map/paths.ts";

export const MAP_DIR = join(ROOT, "godot/data/map");
export const TERRAIN_DIR = join(ROOT, "godot/data/terrain");

/** The map's grid: Miller cylindrical from 84°N, WIDTH x HEIGHT pixels (counties.json's `image`). */
export const WIDTH = 8192;
export const HEIGHT = 4096;
export const LAT_TOP = 84;
const RAD = Math.PI / 180;
const miller = (lat: number): number => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * RAD));
const SCALE = WIDTH / (2 * Math.PI);
const Y_TOP = miller(LAT_TOP);
/** The Earth's radius in km, as scripts/map/sphere.ts has it. */
const EARTH_KM = 6371;

/** Map pixel of lon/lat, as world_map.gd's project() and scripts/map/export.ts have it. */
export function project(lon: number, lat: number): [number, number] {
  return [((lon + 180) / 360) * WIDTH, (Y_TOP - miller(lat)) * SCALE];
}

/** Lon/lat of a map pixel. */
export function unproject(x: number, y: number): [number, number] {
  const lat = (2.5 * Math.atan(Math.exp(0.8 * (Y_TOP - y / SCALE))) - 0.625 * Math.PI) / RAD;
  return [(x / WIDTH) * 360 - 180, lat];
}

/** Km a map pixel spans east to west and north to south at latitude `lat`. */
export function kmPerPixel(lat: number): [number, number] {
  const k = EARTH_KM / SCALE;
  return [k * Math.cos(lat * RAD), k * Math.cos(0.8 * lat * RAD)];
}

/** River widths as crates/mapmesh's rivers.rs draws them (LEAST_WIDTH, WIDTH_PER_WEIGHT, BANKS, the meanders' swing,
 * and the bends given a stretch longer than STRAIGHT, up to BEND_SWING): how far a river's water may reach from its
 * line, in map pixels. */
export function riverReach(weight: number): { banks: number; swing: number } {
  const half = 0.5 * (0.1 + 0.12 * weight);
  return { banks: 1.3 * half, swing: Math.min(0.2 * Math.min(10 * weight, 4), 0.4) };
}
/** How far the bends given a long stretch may swing it (rivers.rs' BEND_SWING), beyond `riverReach`. */
export const BEND_SWING = 0.8;
const STRAIGHT = 1.2;

export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export interface Ground {
  box: Box;
  /** The county number at a map point (0: water), as the county image has it. */
  county(x: number, y: number): number;
  /** Signed distance to the nearest shore of the sea or a lake, positive on land (the coast field, bilinear). */
  shore(x: number, y: number): number;
  /** The land's height in metres (bilinear on the terrain's grid, half a map pixel a cell). */
  height(x: number, y: number): number;
  /** The slope in metres a map pixel, as crates/mapmesh's Ground::grade. */
  grade(x: number, y: number): number;
  /** The share of the land under trees today, 0 to 1 (cover.webp's red: Copernicus LC100 2019). */
  trees(x: number, y: number): number;
  /** How far a point lies outside the nearest river's water as drawn (negative: in it), up to `far`: its banks,
   * `swing` of its meanders' swing and `bends` of the bends a long stretch is given (each 0 to 1). */
  river(x: number, y: number, far?: number, bends?: number, swing?: number): number;
}

const unzst = (file: string): Buffer => zstdDecompressSync(readFileSync(file));

/** The rivers as the map draws them (godot/data/map/rivers.bin.zst, scripts/map/export.ts): "RIV1", points per
 * pixel, line count; per line its weight in thousandths and its points as deltas. */
export function readRivers(): { weight: number; points: [number, number][] }[] {
  const rv = unzst(join(MAP_DIR, "rivers.bin.zst"));
  const words = new Int32Array(rv.buffer, rv.byteOffset, rv.length / 4);
  const perPixel = words[1]!;
  const lines = words[2]!;
  const out: { weight: number; points: [number, number][] }[] = [];
  let k = 3;
  for (let l = 0; l < lines; l++) {
    const weight = words[k++]! / 1000;
    const n = words[k++]!;
    let px = 0;
    let py = 0;
    const points: [number, number][] = [];
    for (let i = 0; i < n; i++) {
      px += words[k++]!;
      py += words[k++]!;
      points.push([px / perPixel, py / perPixel]);
    }
    out.push({ weight, points });
  }
  return out;
}

interface Segment {
  ax: number;
  ay: number;
  bx: number;
  by: number;
  /** The water's half width with its banks' wandering, and its meanders' swing (map pixels). */
  banks: number;
  swing: number;
  /** Whether the stretch is long enough to be given bends as drawn. */
  bent: boolean;
}

/** Reads the map and the terrain for `box` (map pixels). */
export async function loadGround(box: Box): Promise<Ground> {
  const { x0, y0, x1, y1 } = box;
  const ids = unzst(join(MAP_DIR, "county_ids.rg8.zst"));
  const coast = unzst(join(MAP_DIR, "coast.r8.zst"));
  const table = JSON.parse(readFileSync(join(MAP_DIR, "counties.json"), "utf8")) as { coast: { zero: number; stepsPerPixel: number } };
  const { zero, stepsPerPixel } = table.coast;

  // Heights: 16-bit metres on a grid twice the map's, each row's values the differences from the one before.
  const D = 2;
  const HW = WIDTH * D;
  const hx0 = x0 * D;
  const hy0 = y0 * D;
  const hw = (x1 - x0) * D;
  const hh = (y1 - y0) * D;
  const raw = unzst(join(TERRAIN_DIR, "height.i16.zst"));
  const all = new Int16Array(raw.buffer, raw.byteOffset, raw.length / 2);
  const heights = new Float32Array(hw * hh);
  for (let r = 0; r < hh; r++) {
    const row = (hy0 + r) * HW;
    let v = 0;
    for (let c = 0; c < hx0 + hw; c++) {
      v = (v + all[row + c]!) << 16 >> 16;
      if (c >= hx0) heights[r * hw + (c - hx0)] = Math.max(0, v);
    }
  }

  // Woods: cover.webp's red, a pixel or two narrower than the terrain (WebP's limit), read by place.
  const coverFile = join(TERRAIN_DIR, "cover.webp");
  const meta = await sharp(coverFile, { limitInputPixels: false }).metadata();
  const cw = meta.width;
  const sx = cw / HW;
  const left = Math.floor(hx0 * sx);
  const cwBox = Math.min(cw - left, Math.ceil(hw * sx) + 2);
  const cover = await sharp(coverFile, { limitInputPixels: false })
    .extract({ left, top: hy0, width: cwBox, height: hh })
    .extractChannel(0)
    .raw()
    .toBuffer();

  // Rivers, binned by cell for the distance queries.
  const CELL = 2;
  const gw = Math.ceil((x1 - x0) / CELL) + 1;
  const gh = Math.ceil((y1 - y0) / CELL) + 1;
  const cells: Segment[][] = Array.from({ length: gw * gh }, () => []);
  for (const { weight, points } of readRivers()) {
    for (let i = 1; i < points.length; i++) {
      const [a, b] = [points[i - 1]!, points[i]!];
      const s: Segment = { ax: a[0], ay: a[1], bx: b[0], by: b[1], ...riverReach(weight), bent: Math.hypot(b[0] - a[0], b[1] - a[1]) > STRAIGHT };
      const pad = s.banks + s.swing + BEND_SWING + 1;
      const cx0 = Math.max(0, Math.floor((Math.min(s.ax, s.bx) - pad - x0) / CELL));
      const cx1 = Math.min(gw - 1, Math.floor((Math.max(s.ax, s.bx) + pad - x0) / CELL));
      const cy0 = Math.max(0, Math.floor((Math.min(s.ay, s.by) - pad - y0) / CELL));
      const cy1 = Math.min(gh - 1, Math.floor((Math.max(s.ay, s.by) + pad - y0) / CELL));
      for (let cy = cy0; cy <= cy1; cy++) for (let cx = cx0; cx <= cx1; cx++) cells[cy * gw + cx]!.push(s);
    }
  }

  const clampX = (x: number) => Math.min(WIDTH - 1, Math.max(0, x));
  const clampY = (y: number) => Math.min(HEIGHT - 1, Math.max(0, y));
  const coastAt = (cx: number, cy: number) => (coast[clampY(cy) * WIDTH + clampX(cx)]! - zero) / stepsPerPixel;
  const heightAt = (c: number, r: number) =>
    heights[Math.min(hh - 1, Math.max(0, r)) * hw + Math.min(hw - 1, Math.max(0, c))]!;
  const height = (x: number, y: number): number => {
    const fx = (x - x0) * D - 0.5;
    const fy = (y - y0) * D - 0.5;
    const c = Math.floor(fx);
    const r = Math.floor(fy);
    const tx = fx - c;
    const ty = fy - r;
    const top = heightAt(c, r) * (1 - tx) + heightAt(c + 1, r) * tx;
    const bottom = heightAt(c, r + 1) * (1 - tx) + heightAt(c + 1, r + 1) * tx;
    return top * (1 - ty) + bottom * ty;
  };
  return {
    box,
    county: (x, y) => {
      const i = (clampY(Math.floor(y)) * WIDTH + clampX(Math.floor(x))) * 2;
      return ids[i]! | (ids[i + 1]! << 8);
    },
    shore: (x, y) => {
      const fx = x - 0.5;
      const fy = y - 0.5;
      const cx = Math.floor(fx);
      const cy = Math.floor(fy);
      const tx = fx - cx;
      const ty = fy - cy;
      const top = coastAt(cx, cy) * (1 - tx) + coastAt(cx + 1, cy) * tx;
      const bottom = coastAt(cx, cy + 1) * (1 - tx) + coastAt(cx + 1, cy + 1) * tx;
      return top * (1 - ty) + bottom * ty;
    },
    height,
    grade: (x, y) => {
      const gx = height(x + 0.5, y) - height(x - 0.5, y);
      const gy = height(x, y + 0.5) - height(x, y - 0.5);
      return Math.hypot(gx, gy);
    },
    trees: (x, y) => {
      const c = Math.floor(((x - x0) * D) * sx);
      const r = Math.floor((y - y0) * D);
      if (c < 0 || r < 0 || c >= cwBox || r >= hh) return 0;
      return cover[r * cwBox + c]! / 255;
    },
    river: (x, y, far = 3, bends = 0, swing = 1) => {
      const cx = Math.floor((x - x0) / CELL);
      const cy = Math.floor((y - y0) / CELL);
      if (cx < 0 || cy < 0 || cx >= gw || cy >= gh) return far;
      let best = far;
      for (const s of cells[cy * gw + cx]!) {
        const dx = s.bx - s.ax;
        const dy = s.by - s.ay;
        const len2 = dx * dx + dy * dy;
        const t = len2 > 0 ? Math.min(1, Math.max(0, ((x - s.ax) * dx + (y - s.ay) * dy) / len2)) : 0;
        const d = Math.hypot(x - (s.ax + t * dx), y - (s.ay + t * dy)) - s.banks - swing * s.swing - (s.bent ? bends * BEND_SWING : 0);
        if (d < best) best = d;
      }
      return best;
    },
  };
}
