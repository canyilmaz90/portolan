// The cover of 1490, not of 2004 (P-40).
//
// `scripts/terrain/cover.ts` reduces today's land cover (Copernicus LC100, 2019) to the terrain grid. Today's cover
// shows the 1950s reforestation of the Mediterranean slopes and modern intensive farmland, so Liguria, the Riviera
// and the Apennines read as one forest, and the Roman Campagna and the Pontine Marshes as farmland, with no wetland
// in the Po views. The world of 1490 was not that: the Mediterranean hillsides below about 1,000 m were cleared for
// terraces, olives, vines, chestnut and pasture (the woodland pushed onto the ridges, beech and fir above), and the
// Pontine, the Maremma, the Po delta's valli, the Valli Veronesi, the Camargue, the Neretva delta, the Albufera of
// Valencia and the Guadalquivir marismas were marshes, drained only in the modern age.
//
// The direction of the task is a 1490 cover layer from a gridded land-use reconstruction, KK10 or HYDE, applied at
// its coarse resolution over the fine modern cover (so the fine pattern — relief, valleys, altitude — stays, but the
// totals per area match 1490), modulated by altitude and slope from the heights the export already reads, plus the
// marshes of 1490 kept in `data/places/marshes-1490.json` (Italy) and `data/places/marshes-1490-world.json` (the rest
// of the Mediterranean). That coarse-rescaling hook is `applyLandUse1490` below: it takes a 5-arc-minute crop and
// pasture grid for ~1500 and rescales the fine cover to match it per cell, ready for the real HYDE/KK10 grid.
//
// The gridded sources are not yet fetched (see scripts/terrain/sources.json): HYDE 3.3 and 3.2 sit behind a bot
// check on landuse.sites.uu.nl and Yoda, and ISIMIP's HYDE-derived files cover 1861 onward, so neither is in
// `data/raw/terrain`. Until the grid is dropped in, `cover1490` applies the parts that are certain and hold on their
// own — the marshes, and the cleared-slope/altitude correction that removes the reforestation and the conifer
// plantations of the last century over the Mediterranean climate belt — and leaves the crop/pasture totals for HYDE.
//
// The correction's extent is a smooth field, not a box (the first rule: no perfect geometry — a latitude/longitude
// rectangle's straight edges would read as ruled lines through the Alps, Provence and Dalmatia once forests are drawn
// again). It is the product of three soft factors: latitude (full across 36–46 N, gone below 33 N and above 49 N),
// distance from the Mediterranean sea (full within ~1.6° of the coast, gone ~4° inland), and a longitude ramp that
// keeps the open Atlantic (west of -7° E) untouched. The Mediterranean sea itself is flooded from the map's own coast
// field with the Strait of Gibraltar gated off, so the field follows the land and fades with no edge anywhere.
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

/** The Mediterranean belt's outer box in lon/lat: the correction's weight is 0 outside it, so it is only ever built
 * and applied there. */
export const MED_BOX = { west: -12, east: 32, south: 30, north: 48 } as const;

/** Deep-sea seed points in the Mediterranean and its connected seas (western basin, Tyrrhenian, Ionian, Adriatic,
 * Aegean). Several, so the flood is whole even where a narrow strait is drawn as land at this grid. */
const MED_SEEDS: [number, number][] = [
  [5, 40],
  [12, 40],
  [18, 38],
  [15, 42.5],
  [25, 37],
];

/** Sea cells at the Strait of Gibraltar, cut from the flood so the Mediterranean stays apart from the open Atlantic
 * (which is not Mediterranean climate and must stay untouched). */
const gibraltarGate = (lon: number, lat: number): boolean => lon >= -6.2 && lon <= -5.0 && lat >= 35.5 && lat <= 36.5;

/** How far (in cover pixels) the correction reaches inland from the Mediterranean coast: full within ~1.6° (~75 px),
 * gone by ~4° (~180 px). Italy, Provence, Dalmatia and Greece are all within ~1.5° of the sea, so they stay full. */
const COAST_FULL_PX = 75;
const COAST_GONE_PX = 180;

export const smoothstep = (a: number, b: number, v: number): number => {
  const t = Math.max(0, Math.min(1, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** The correction's weight by latitude: full across 36–46 N, gone below 33 N and above 49 N (wide, soft bands). */
export const latitudeWeight = (lat: number): number =>
  smoothstep(33, 36, lat) * (1 - smoothstep(45.5, 49, lat));

/** The correction's weight by longitude: off the open Atlantic — gone west of -7° E, full by -4° E (the Atlantic
 * facade of Iberia and France is not Mediterranean). */
export const atlanticWeight = (lon: number): number => smoothstep(-7, -4, lon);

/** The correction's weight by distance from the Mediterranean coast: full by the shore, fading smoothly inland. */
const coastWeight = (px: number): number => 1 - smoothstep(COAST_FULL_PX, COAST_GONE_PX, px);

/** A flood-filled sea mask and its box (local, not the whole grid). */
export interface SeaMask {
  mask: Uint8Array;
  x0: number;
  y0: number;
  w: number;
  h: number;
}

/**
 * The Mediterranean sea (and its connected seas) as a mask on the cover grid, flooded from the seeds over the sea
 * field (`land <= 0`, the signed coast field). The Strait of Gibraltar is gated off so the Atlantic stays apart; the
 * Dardanelles and the Bosphorus are narrower than a pixel here, so the Black Sea stays apart too. Only the box of
 * `MED_BOX` is visited.
 */
export function mediterraneanSea(land: Float32Array, W: number, H: number, latTop: number): SeaMask {
  const x0 = Math.max(0, Math.floor(projectX(MED_BOX.west, W)));
  const x1 = Math.min(W - 1, Math.ceil(projectX(MED_BOX.east, W)));
  const y0 = Math.max(0, Math.floor(projectY(MED_BOX.north, W, H, latTop)));
  const y1 = Math.min(H - 1, Math.ceil(projectY(MED_BOX.south, W, H, latTop)));
  const bw = x1 - x0 + 1;
  const bh = y1 - y0 + 1;
  const mask = new Uint8Array(bw * bh);
  const gate = new Uint8Array(bw * bh);
  for (let ly = 0; ly < bh; ly++) {
    for (let lx = 0; lx < bw; lx++) {
      if (gibraltarGate(unprojectLon(x0 + lx, W), unprojectLat(y0 + ly, W, H, latTop))) gate[ly * bw + lx] = 1;
    }
  }
  let frontier: number[] = [];
  for (const [lon, lat] of MED_SEEDS) {
    const sx = Math.round(projectX(lon, W)) - x0;
    const sy = Math.round(projectY(lat, W, H, latTop)) - y0;
    if (sx < 0 || sx >= bw || sy < 0 || sy >= bh) continue;
    const i = sy * bw + sx;
    if (land[(y0 + sy) * W + x0 + sx]! <= 0 && !gate[i] && !mask[i]) {
      mask[i] = 1;
      frontier.push(i);
    }
  }
  while (frontier.length > 0) {
    const next: number[] = [];
    for (const i of frontier) {
      const lx = i % bw;
      const ly = (i / bw) | 0;
      for (const [dx, dy] of [
        [1, 0],
        [-1, 0],
        [0, 1],
        [0, -1],
      ] as const) {
        const nx = lx + dx;
        const ny = ly + dy;
        if (nx < 0 || nx >= bw || ny < 0 || ny >= bh) continue;
        const ni = ny * bw + nx;
        if (mask[ni] || gate[ni]) continue;
        if (land[(y0 + ny) * W + x0 + nx]! > 0) continue;
        mask[ni] = 1;
        next.push(ni);
      }
    }
    frontier = next;
  }
  return { mask, x0, y0, w: bw, h: bh };
}

/**
 * Approximate distance (in cover-grid pixels) to the nearest sea cell of `sea`'s mask, by the 3-4 chamfer over the
 * sea's own box. Sea cells are 0; everything else the distance to the nearest sea, so the fade is smooth and has no
 * hard edge (a 4-neighbour flood would leave diamond-shaped steps).
 */
export function distanceToSea(sea: SeaMask): Float32Array {
  const { mask, w, h } = sea;
  const d = new Float32Array(w * h);
  d.fill(1e9);
  for (let i = 0; i < w * h; i++) if (mask[i]) d[i] = 0;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      if (mask[i]) continue;
      let best = d[i]!;
      if (x > 0) best = Math.min(best, d[i - 1]! + 3);
      if (y > 0) {
        best = Math.min(best, d[i - w]! + 3);
        if (x > 0) best = Math.min(best, d[i - 1 - w]! + 4);
        if (x < w - 1) best = Math.min(best, d[i + 1 - w]! + 4);
      }
      d[i] = best;
    }
  }
  for (let y = h - 1; y >= 0; y--) {
    for (let x = w - 1; x >= 0; x--) {
      const i = y * w + x;
      if (mask[i]) continue;
      let best = d[i]!;
      if (x < w - 1) best = Math.min(best, d[i + 1]! + 3);
      if (y < h - 1) {
        best = Math.min(best, d[i + w]! + 3);
        if (x < w - 1) best = Math.min(best, d[i + 1 + w]! + 4);
        if (x > 0) best = Math.min(best, d[i - 1 + w]! + 4);
      }
      d[i] = best;
    }
  }
  for (let i = 0; i < w * h; i++) d[i] = mask[i] ? 0 : d[i]! / 3;
  return d;
}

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
 * the marshes laid in as open wet ground, and, over the Mediterranean climate belt, the last century's reforestation
 * and conifer plantations cut back by altitude and slope, weighted by a smooth field (latitude, distance from the
 * Mediterranean coast, and off the Atlantic) so the correction follows the land and has no edge anywhere. The HYDE
 * grid's crop/pasture rescaling is not applied until it is fetched.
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
  // The correction's smooth weight: latitude and the Atlantic per row/column, the coast by distance from the sea.
  const sea = mediterraneanSea(land, W, H, latTop);
  const dSea = distanceToSea(sea);
  const latW = new Float32Array(H);
  for (let y = 0; y < H; y++) latW[y] = latitudeWeight(unprojectLat(y, W, H, latTop));
  const atlW = new Float32Array(W);
  for (let x = 0; x < W; x++) atlW[x] = atlanticWeight(unprojectLon(x, W));
  const out = cover.slice();
  for (let y = 0; y < H; y++) {
    const ly = y - sea.y0;
    const inBox = ly >= 0 && ly < sea.h;
    const latF = latW[y]!;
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
      const lx = x - sea.x0;
      if (!inBox || lx < 0 || lx >= sea.w) continue;
      const w = latF * atlW[x]! * coastWeight(dSea[ly * sea.w + lx]!);
      if (w <= 0) continue;
      const h = Math.max(0, heights[i]!);
      out[4 * i] = cover[4 * i]! * (1 - w * (1 - treeKeep(h, slope[i]!)));
      out[4 * i + 1] = cover[4 * i + 1]! * (1 - w * (1 - coniferKeep(h)));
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
  { name: "Provence <600 m", west: 4.5, east: 6.5, south: 43.1, north: 44.2, maxHeight: 600 },
  { name: "Camargue", west: 4.3, east: 4.8, south: 43.3, north: 43.7 },
  { name: "Dalmatia coast <600 m", west: 15.3, east: 18.3, south: 42.4, north: 44.6, maxHeight: 600 },
  { name: "Valencia huerta", west: -0.8, east: 0.0, south: 39.2, north: 39.7, maxHeight: 200 },
];
