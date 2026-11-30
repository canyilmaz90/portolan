// The cover of 1490, not of 2004 (P-40).
//
// `scripts/terrain/cover.ts` reduces today's land cover (Copernicus LC100, 2019) to the terrain grid. Today's cover
// shows the 1950s reforestation of the Mediterranean slopes and modern intensive farmland, so Liguria, the Riviera
// and the Apennines read as one forest, and the Roman Campagna and the Pontine Marshes as farmland, with no wetland
// in the Po views. The world of 1490 was not that: the Mediterranean hillsides below about 1,000 m were cleared for
// terraces, olives, vines, chestnut and pasture (the woodland pushed onto the ridges, beech and fir above), and the
// Pontine, the Maremma, the Po delta's valli and the Valli Veronesi were marshes, drained only in the modern age.
//
// The direction of the task is a 1490 cover layer from a gridded land-use reconstruction, KK10 or HYDE, applied at
// its coarse resolution over the fine modern cover (so the fine pattern — relief, valleys, altitude — stays, but the
// totals per area match 1490), modulated by altitude and slope from the heights the export already reads, plus the
// marshes of 1490 kept in `data/places/marshes-1490.json`. That coarse-rescaling hook is `applyLandUse1490` below: it
// takes a 5-arc-minute crop and pasture grid for ~1500 and rescales the fine cover to match it per cell, ready for
// the real HYDE/KK10 grid.
//
// The gridded sources are not yet fetched in this worktree (see the report): KK10 is a single 18.5 GB NetCDF-4 on
// PANGAEA and HYDE 3.3's gridded files sit behind an Anubis challenge on landuse.sites.uu.nl, so neither is in
// `data/raw/terrain` yet. Until the grid is dropped in, `cover1490` applies the parts that are certain and hold on
// their own — the marshes, and the cleared-slope/altitude correction that removes the reforestation and the conifer
// plantations of the last century within Italy — and leaves the crop/pasture totals for the HYDE grid.
//
// Sources named in this module:
// - Kaplan, J.O., Krumhardt, K.M. & Zimmermann, N. (2009). The prehistoric and preindustrial deforestation of Europe.
//   Quaternary Science Reviews 28, 3016-3034. KK10 scenario (Kaplan & Krumhardt 2011), PANGAEA 10.1594/PANGAEA.871369,
//   CC BY 3.0; 5 arc-minutes, one year a step, 8000 BP-AD 1850, variable `land_use` (the share of each cell under any
//   land use); a single 18.5 GB NetCDF-4.
// - Klein Goldewijk, K., Beusen, A., Doelman, J. & Stehfest, E. (2017). Anthropogenic land use estimates for the
//   Holocene - HYDE 3.2. Earth System Science Data 9, 927-953 (the HYDE 3.3 release, updated 2024, cites this paper);
//   DOI 10.24416/UU01-94FNH0, CC BY 4.0; 5 arc-minutes, cropland and grazing (pasture, converted and natural
//   rangeland) separately, decade-to-century steps (about 100 years around AD 1500).
//
// HYDE 3.3 is the better fit for the cover: it is global like the cover, and it splits cropland from pasture, which
// is exactly the crop/pasture split the terraces-and-pasture look needs. KK10 has a yearly AD 1490 but one merged
// `land_use` fraction and is Europe-conceived; its NetCDF-4 is also far harder to read without an HDF5 library.

import { readFileSync } from "node:fs";

/** Degrees to radians. */
export const RAD = Math.PI / 180;
/** Miller cylindrical latitude, as scripts/terrain/export.ts. */
export const miller = (lat: number): number => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * RAD));
export const inverseMiller = (y: number): number => (2.5 * Math.atan(Math.exp(0.8 * y)) - 0.625 * Math.PI) / RAD;

/** The cover grid's column for a longitude (Miller keeps longitude linear). */
export const projectX = (lon: number, W: number): number => ((lon + 180) / 360) * W;
/** The cover grid's row for a latitude. */
export const projectY = (lat: number, W: number, H: number, latTop: number): number =>
  (miller(latTop) - miller(lat)) * (W / (2 * Math.PI));
export const unprojectLon = (x: number, W: number): number => (x / W) * 360 - 180;
export const unprojectLat = (y: number, W: number, H: number, latTop: number): number =>
  inverseMiller(miller(latTop) - (y * 2 * Math.PI) / W);

/** A hand-kept marsh of 1490, as `data/places/marshes-1490.json`. */
export interface Marsh {
  name: string;
  kind: string;
  source: string;
  /** A coarse polygon in lon/lat. */
  ring: [number, number][];
}
export interface MarshesFile {
  about?: string;
  marshes: Marsh[];
}
export const loadMarshes = (path: string): Marsh[] =>
  (JSON.parse(readFileSync(path, "utf8")) as MarshesFile).marshes;

/**
 * Italy (and its seas' margin) where the cleared-slope/altitude correction applies. The reforestation the correction
 * removes is a Mediterranean phenomenon (the rest of the world waits for the HYDE grid), and every area the task
 * names — Liguria, the Mugello, the Casentino, the Campagna, the Pontine, the Po delta, the Lomellina — lies in it.
 */
export const REGION = { west: 6, east: 19, south: 36.5, north: 47.5 } as const;

export const smoothstep = (a: number, b: number, v: number): number => {
  const t = Math.max(0, Math.min(1, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/**
 * How much of today's broadleaf/closed forest stands in 1490 on the Mediterranean slopes, by altitude (m) and slope
 * (m/m). Below ~500 m the slopes were olive, vine and field; up to ~1,500 m chestnut coppice and terraced pasture,
 * with the beech belt only from about 1,000 m. Today's woodland on those slopes is largely the 1950s replanting, so
 * it is cut back to a fraction, kept a little more on the steep ground (which was left as pasture and thin wood) and
 * kept whole in the beech belt and above.
 */
export const treeKeep = (h: number, slope: number): number => {
  const byAltitude = 0.38 + 0.57 * smoothstep(500, 1500, h);
  const bySlope = 1 - 0.18 * smoothstep(0.12, 0.45, slope);
  return byAltitude * bySlope;
};

/**
 * How much of today's conifers stand in 1490. Today's pines on the lower slopes are the 1950s plantations; only the
 * natural fir and spruce of the upper belt (and the larch higher still) remain, so conifers are cut hard below
 * ~700 m and kept from ~2,000 m.
 */
export const coniferKeep = (h: number): number => 0.22 + 0.78 * smoothstep(700, 2000, h);

/** A representative terrain-pixel size in metres at 45 N (the correction's slopes are approximate). */
export const CELL_M = 2000;

/**
 * A smoothed magnitude of the height gradient (m/m), central differences in metres a cell divided by `CELL_M`, then
 * one [1, 2, 1] pass along x and y. Returns a fresh Float32Array.
 */
export function slopeField(heights: Float32Array, W: number, H: number): Float32Array {
  const mag = new Float32Array(W * H);
  for (let y = 1; y < H - 1; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      const dx = heights[y * W + ((x + 1) % W)]! - heights[y * W + ((x + W - 1) % W)]!;
      const dy = heights[i + W]! - heights[i - W]!;
      mag[i] = Math.sqrt(dx * dx + dy * dy) / 2 / CELL_M;
    }
  }
  const pass = (src: Float32Array, dst: Float32Array) => {
    for (let y = 1; y < H - 1; y++) {
      for (let x = 0; x < W; x++) {
        const i = y * W + x;
        dst[i] = (src[y * W + ((x + W - 1) % W)]! + 2 * src[i]! + src[y * W + ((x + 1) % W)]!) / 4;
      }
    }
    for (let y = 1; y < H - 1; y++) {
      for (let x = 0; x < W; x++) {
        const i = y * W + x;
        dst[i] = (src[i - W]! + 2 * src[i]! + src[i + W]!) / 4;
      }
    }
  };
  const tmp = new Float32Array(W * H);
  pass(mag, tmp);
  pass(tmp, mag);
  return mag;
}

/**
 * Rasterizes the marshes into a soft mask (0..1, 1 inside) at the cover grid. Each ring is filled by scanline in its
 * bounding box, then feathered a few pixels so a marsh fades into the land around it rather than reading as a stamp.
 */
export function rasterizeMarshes(marshes: Marsh[], W: number, H: number, latTop: number): Float32Array {
  const mask = new Float32Array(W * H);
  const FEATHER = 3;
  for (const marsh of marshes) {
    const xs = marsh.ring.map(([lon]) => projectX(lon, W));
    const ys = marsh.ring.map(([, lat]) => projectY(lat, W, H, latTop));
    const [minX, maxX] = [Math.floor(Math.min(...xs)) - FEATHER - 1, Math.ceil(Math.max(...xs)) + FEATHER + 1];
    const [minY, maxY] = [Math.floor(Math.min(...ys)) - FEATHER - 1, Math.ceil(Math.max(...ys)) + FEATHER + 1];
    // Scanline fill (a coarse, roughly-convex ring, so no holes).
    for (let y = Math.max(0, minY); y < Math.min(H, maxY); y++) {
      const cy = y + 0.5;
      const crossings: number[] = [];
      for (let k = 0; k < xs.length; k++) {
        const [xa, ya] = [xs[k]!, ys[k]!];
        const [xb, yb] = [xs[(k + 1) % xs.length]!, ys[(k + 1) % ys.length]!];
        if ((ya <= cy && yb > cy) || (yb <= cy && ya > cy)) crossings.push(xa + ((cy - ya) / (yb - ya)) * (xb - xa));
      }
      crossings.sort((a, b) => a - b);
      for (let k = 0; k + 1 < crossings.length; k += 2) {
        const x0 = Math.max(0, Math.floor(crossings[k]!));
        const x1 = Math.min(W - 1, Math.ceil(crossings[k + 1]!));
        for (let x = x0; x <= x1; x++) mask[y * W + x] = 1;
      }
    }
    // Feather within the expanded box: a [1, 2, 1] / 4 pass along x then y, three times.
    const w = maxX - minX;
    const h = maxY - minY;
    const box = new Float32Array(w * h);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) box[y * w + x] = mask[(minY + y) * W + minX + x]!;
    const tmp = new Float32Array(w * h);
    for (let n = 0; n < FEATHER; n++) {
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const [l, c, r] = [Math.max(0, x - 1), x, Math.min(w - 1, x + 1)];
          tmp[y * w + x] = (box[y * w + l]! + 2 * box[y * w + c]! + box[y * w + r]!) / 4;
        }
      }
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const [t, c, b] = [Math.max(0, y - 1), y, Math.min(h - 1, y + 1)];
          box[y * w + x] = (tmp[t * w + x]! + 2 * tmp[c * w + x]! + tmp[b * w + x]!) / 4;
        }
      }
    }
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) mask[(minY + y) * W + minX + x] = box[y * w + x]!;
  }
  return mask;
}

/** A coarse 5-arc-minute crop/pasture grid (0..1 each), NW origin, as HYDE/KK10 give it. */
export interface LandUse1490 {
  w: number;
  h: number;
  /** Cropland share of each cell, 0..1. */
  crop: Float32Array;
  /** Pasture (and converted grazing) share of each cell, 0..1. */
  pasture: Float32Array;
}

/**
 * The coarse rescaling hook the task's direction asks for: given the share of each coarse cell under crops and
 * pasture around 1500, move the fine cover's crop share (blue) toward the target, and turn the freed or newly used
 * land into or out of the open ground, so the fine pattern stays but the totals per area match 1490. Pure and tested
 * on synthetic grids; wired to the real HYDE grid once it is fetched. Not applied by `cover1490` until then.
 */
export function applyLandUse1490(
  cover: Float32Array,
  W: number,
  H: number,
  land: Float32Array,
  use: LandUse1490,
): Float32Array {
  const out = cover.slice();
  const scale = W / use.w; // coarse cell in fine pixels (a coarse cell is square)
  for (let cy = 0; cy < use.h; cy++) {
    for (let cx = 0; cx < use.w; cx++) {
      const cell = cy * use.w + cx;
      const targetCrop = use.crop[cell]!;
      const y0 = Math.floor(cy * scale);
      const y1 = Math.min(H, Math.floor((cy + 1) * scale));
      const x0 = Math.floor(cx * scale);
      const x1 = Math.min(W, Math.floor((cx + 1) * scale));
      // The fine cells' own crop share over their land.
      let [cropSum, n] = [0, 0];
      for (let y = y0; y < y1; y++) {
        for (let x = x0; x < x1; x++) {
          const i = y * W + x;
          if (land[i]! <= 0) continue;
          cropSum += cover[4 * i + 2]! / 255;
          n++;
        }
      }
      if (!n) continue;
      const crop = cropSum / n;
      // Scale the fine crop share so the coarse cell's mean becomes the 1490 target; the fine pattern stays, and the
      // land the change frees (or takes up) is open ground, not trees (forest is corrected by altitude elsewhere).
      const ratio = crop > 1e-3 ? targetCrop / crop : 0;
      for (let y = y0; y < y1; y++) {
        for (let x = x0; x < x1; x++) {
          const i = y * W + x;
          if (land[i]! <= 0) continue;
          out[4 * i + 2] = Math.max(0, Math.min(255, cover[4 * i + 2]! * ratio));
        }
      }
    }
  }
  return out;
}

/**
 * The cover of 1490: the modern cover (r trees, g conifers' share of trees, b crops, a not-bare, each 0..255) with
 * the marshes laid in as open wet ground, and, within Italy, the last century's reforestation and conifer plantations
 * cut back by altitude and slope. The HYDE grid's crop/pasture rescaling is not applied until it is fetched.
 */
export function cover1490(
  cover: Float32Array,
  heights: Float32Array,
  land: Float32Array,
  W: number,
  H: number,
  latTop: number,
  marshes: Marsh[],
): Float32Array {
  // Sea clamped to 0 so a coastal land cell doesn't read the seabed as a cliff for the slope.
  const landHeights = new Float32Array(W * H);
  for (let i = 0; i < W * H; i++) landHeights[i] = land[i]! > 0 ? Math.max(0, heights[i]!) : 0;
  const slope = slopeField(landHeights, W, H);
  const marsh = rasterizeMarshes(marshes, W, H, latTop);
  const x0 = projectX(REGION.west, W);
  const x1 = projectX(REGION.east, W);
  const y0 = projectY(REGION.north, W, H, latTop);
  const y1 = projectY(REGION.south, W, H, latTop);
  const out = cover.slice();
  for (let y = 0; y < H; y++) {
    const inRegion = y >= y0 && y <= y1;
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (land[i]! <= 0) continue;
      const m = marsh[i]!;
      if (m > 0) {
        out[4 * i] = cover[4 * i]! * (1 - m);
        out[4 * i + 1] = cover[4 * i + 1]! * (1 - m);
        out[4 * i + 2] = cover[4 * i + 2]! * (1 - m);
        out[4 * i + 3] = cover[4 * i + 3]! * (1 - m) + 255 * m;
        continue;
      }
      if (inRegion && x >= x0 && x <= x1) {
        const h = Math.max(0, heights[i]!);
        out[4 * i] = cover[4 * i]! * treeKeep(h, slope[i]!);
        out[4 * i + 1] = cover[4 * i + 1]! * coniferKeep(h);
      }
    }
  }
  return out;
}

/** A named area for the before/after report: a lon/lat box, optionally restricted to a height band (m). */
export interface Area {
  name: string;
  west: number;
  east: number;
  south: number;
  north: number;
  /** Restrict to heights >= this, if given. */
  minHeight?: number;
  /** Restrict to heights <= this, if given. */
  maxHeight?: number;
}

/** The shares of a cover over an area: forest, conifer-of-forest, crops, open vegetated ground, bare. */
export interface Shares {
  forest: number;
  conifer: number;
  crops: number;
  open: number;
  bare: number;
}

/** Mean cover shares over land in an area's box (and its height band, if any). */
export function shares(
  cover: Float32Array,
  heights: Float32Array,
  land: Float32Array,
  W: number,
  H: number,
  latTop: number,
  area: Area,
): Shares {
  const x0 = Math.max(0, Math.floor(projectX(area.west, W)));
  const x1 = Math.min(W - 1, Math.ceil(projectX(area.east, W)));
  const y0 = Math.max(0, Math.floor(projectY(area.north, W, H, latTop)));
  const y1 = Math.min(H - 1, Math.ceil(projectY(area.south, W, H, latTop)));
  let [r, g, b, o, bare, n] = [0, 0, 0, 0, 0, 0];
  for (let y = y0; y <= y1; y++) {
    for (let x = x0; x <= x1; x++) {
      const i = y * W + x;
      if (land[i]! <= 0) continue;
      const h = heights[i]!;
      if (area.minHeight !== undefined && h < area.minHeight) continue;
      if (area.maxHeight !== undefined && h > area.maxHeight) continue;
      const rr = cover[4 * i]!;
      const gg = cover[4 * i + 1]!;
      const bb = cover[4 * i + 2]!;
      const aa = cover[4 * i + 3]!;
      r += rr;
      g += rr > 0 ? gg : 0;
      b += bb;
      o += Math.max(0, aa - rr - bb);
      bare += 255 - aa;
      n++;
    }
  }
  if (!n) return { forest: 0, conifer: 0, crops: 0, open: 0, bare: 0 };
  const div = n * 255;
  return { forest: r / div, conifer: g / (r || 1), crops: b / div, open: o / div, bare: bare / div };
}

/** The areas the task names, for the report printed by `npm run terrain:export`. */
export const AREAS: Area[] = [
  { name: "Liguria coast <600 m", west: 7.5, east: 9.6, south: 43.75, north: 44.6, maxHeight: 600 },
  { name: "Mugello", west: 11.0, east: 11.6, south: 43.8, north: 44.15 },
  { name: "Casentino >1000 m", west: 11.5, east: 12.1, south: 43.6, north: 43.9, minHeight: 1000 },
  { name: "Roman Campagna", west: 12.2, east: 13.0, south: 41.6, north: 42.2 },
  { name: "Pontine plain", west: 12.7, east: 13.3, south: 41.25, north: 41.6 },
  { name: "Po delta", west: 12.1, east: 12.6, south: 44.75, north: 45.1 },
  { name: "Lomellina", west: 8.4, east: 9.1, south: 44.9, north: 45.35 },
];
