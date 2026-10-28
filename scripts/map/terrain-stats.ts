// Physical facts about pieces of land, for the map's metadata and for the people and agents who author regions:
// mean and highest elevation, how rugged the land is, and the major rivers that cross it. Elevation comes from the
// built terrain tiles (build/terrain/height, level 3: a grid of two minutes of arc, about 3.7 km), so the map
// build needs no raw raster; each shape is rasterized onto that grid by its cells' centers.

import { existsSync } from "node:fs";
import { join } from "node:path";
import type { FeatureCollection, LineString, MultiLineString, MultiPolygon, Polygon, Position } from "geojson";
import sharp from "sharp";
import type { MapPhysical } from "./meta.ts";
import { decodeHeight, HEIGHT_LEVELS, TILE_PX, tileGrid } from "./terrain.ts";
import { polygonsOf } from "./geom.ts";
import { ROOT } from "./paths.ts";
import type { RiverProps } from "./water.ts";

type Shape = Polygon | MultiPolygon;

/** Rivers of this scale rank or lower count as a land's major rivers. */
const MAJOR_RIVER_RANK = 8;
/** At most this many rivers are listed, the greatest first. */
const MAX_RIVERS = 4;

export interface Grid {
  w: number;
  h: number;
  /** Metres above sea level, row by row from the north-west. */
  height: Float32Array;
}

/** Level 3 (about 3.7 km a pixel) is plenty for a subregion's elevation and ruggedness, at a quarter of level 4's memory. */
const STATS_LEVEL = Math.min(3, HEIGHT_LEVELS - 1);

/** The elevation grid at STATS_LEVEL. */
export async function heightGrid(): Promise<Grid> {
  const level = STATS_LEVEL;
  const { cols, rows } = tileGrid(level);
  const [w, h] = [cols * TILE_PX, rows * TILE_PX];
  const height = new Float32Array(w * h);
  for (let ty = 0; ty < rows; ty++) {
    for (let tx = 0; tx < cols; tx++) {
      const file = join(ROOT, `build/terrain/height/${level}/${tx}-${ty}.webp`);
      if (!existsSync(file)) continue; // all sea
      const data = await sharp(file).extractChannel(0).raw().toBuffer();
      for (let y = 0; y < TILE_PX; y++) {
        for (let x = 0; x < TILE_PX; x++) height[(ty * TILE_PX + y) * w + tx * TILE_PX + x] = decodeHeight(data[y * TILE_PX + x]!);
      }
    }
  }
  return { w, h, height };
}

const cellLon = (g: Grid, x: number) => -180 + ((x + 0.5) * 360) / g.w;
const cellLat = (g: Grid, y: number) => 90 - ((y + 0.5) * 180) / g.h;
const cellAt = (g: Grid, [lon, lat]: Position) => {
  const x = Math.min(g.w - 1, Math.max(0, Math.floor(((lon! + 180) / 360) * g.w)));
  const y = Math.min(g.h - 1, Math.max(0, Math.floor(((90 - lat!) / 180) * g.h)));
  return y * g.w + x;
};

/** Which shape each grid cell's center lies in (-1: none), by scanline: crossings per row, filled in pairs. */
export function rasterize(g: Grid, shapes: Shape[]): Int32Array {
  const owner = new Int32Array(g.w * g.h).fill(-1);
  shapes.forEach((shape, index) => {
    for (const rings of polygonsOf(shape)) {
      const crossings = new Map<number, number[]>();
      for (const ring of rings) {
        for (let i = 1; i < ring.length; i++) {
          const [[lon0, lat0], [lon1, lat1]] = [ring[i - 1]!, ring[i]!];
          if (lat0 === lat1) continue;
          const [lo, hi] = [Math.min(lat0!, lat1!), Math.max(lat0!, lat1!)];
          // Rows whose center latitude lies in [lo, hi): y from the north.
          const yFirst = Math.max(0, Math.ceil(((90 - hi) * g.h) / 180 - 0.5));
          const yLast = Math.min(g.h - 1, Math.floor(((90 - lo) * g.h) / 180 - 0.5));
          for (let y = yFirst; y <= yLast; y++) {
            const lat = cellLat(g, y);
            if (lat < lo || lat >= hi) continue;
            const lon = lon0! + ((lat - lat0!) / (lat1! - lat0!)) * (lon1! - lon0!);
            const list = crossings.get(y) ?? [];
            list.push(lon);
            crossings.set(y, list);
          }
        }
      }
      for (const [y, list] of crossings) {
        list.sort((a, b) => a - b);
        for (let k = 0; k + 1 < list.length; k += 2) {
          const xFirst = Math.max(0, Math.ceil(((list[k]! + 180) * g.w) / 360 - 0.5));
          const xLast = Math.min(g.w - 1, Math.floor(((list[k + 1]! + 180) * g.w) / 360 - 0.5));
          for (let x = xFirst; x <= xLast; x++) if (cellLon(g, x) >= list[k]! && cellLon(g, x) < list[k + 1]!) owner[y * g.w + x] = index;
        }
      }
    }
  });
  return owner;
}

/**
 * Elevation (mean and highest, metres), ruggedness (the standard deviation of elevation, metres: a plateau is high
 * but smooth) and major rivers for each shape. A shape smaller than a cell takes the cell at `fallback[i]`.
 */
export function physicalStats(
  g: Grid,
  shapes: Shape[],
  fallback: [number, number][],
  rivers: FeatureCollection<LineString | MultiLineString, RiverProps>,
): Omit<MapPhysical, "lakes">[] {
  const owner = rasterize(g, shapes);
  const n = shapes.length;
  const [count, sum, sumSq, peak] = [new Float64Array(n), new Float64Array(n), new Float64Array(n), new Float64Array(n)];
  for (let i = 0; i < owner.length; i++) {
    const f = owner[i]!;
    if (f < 0) continue;
    const e = g.height[i]!;
    count[f]!++;
    sum[f]! += e;
    sumSq[f]! += e * e;
    if (e > peak[f]!) peak[f] = e;
  }
  const crossing = Array.from({ length: n }, () => new Map<string, { rank: number; points: number }>());
  for (const river of rivers.features) {
    const { name, rank } = river.properties;
    if (!name || rank > MAJOR_RIVER_RANK) continue;
    const lines = river.geometry.type === "LineString" ? [river.geometry.coordinates] : river.geometry.coordinates;
    for (const p of lines.flat()) {
      const f = owner[cellAt(g, p)]!;
      if (f < 0) continue;
      const seen = crossing[f]!.get(name) ?? { rank, points: 0 };
      seen.rank = Math.min(seen.rank, rank);
      seen.points++;
      crossing[f]!.set(name, seen);
    }
  }
  return shapes.map((_, f) => {
    if (count[f] === 0) {
      const e = Math.round(g.height[cellAt(g, fallback[f]!)]!);
      return { elevation: e, peak: e, rugged: 0, rivers: [] };
    }
    const mean = sum[f]! / count[f]!;
    return {
      elevation: Math.round(mean),
      peak: Math.round(peak[f]!),
      rugged: Math.round(Math.sqrt(Math.max(0, sumSq[f]! / count[f]! - mean * mean))),
      rivers: [...crossing[f]!]
        .sort((a, b) => a[1].rank - b[1].rank || b[1].points - a[1].points)
        .slice(0, MAX_RIVERS)
        .map(([name]) => name),
    };
  });
}
