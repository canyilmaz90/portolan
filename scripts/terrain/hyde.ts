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
// The direction of the task is a 1490 cover layer from a gridded land-use reconstruction, KK10 or HYDE, applied over
// the fine modern cover (so the fine pattern — relief, valleys, altitude — stays, but the totals per area match 1490),
// modulated by altitude and slope from the heights the export already reads, plus the marshes of 1490 kept in
// `data/places/marshes-1490.json` (Italy) and `data/places/marshes-1490-world.json` (the rest of the Mediterranean).
//
// That gridded layer is the AD 1500 step of HYDE 3.2, read from the Anthromes 12K bundle (scripts/terrain/sources.json,
// the only plain-HTTPS copy): `readHyde1500` reads the 5-arc-minute cropland and grazing GeoTIFFs, `resampleHydeToCover`
// resamples them onto the cover's Miller grid and blurs them (no cell edge), and `cover1490` applies them everywhere.
// The 1500 data sets how much crop and wood each neighbourhood has; `placeByScore` lays the fine pattern over it: each
// of today's cover and a "best ground" score (slope and altitude, the modern cover's own crop/forest in it) is turned
// into its deviation from the local mean over a smooth window of about the data's cell size and added to the 1500
// target, so the local mean stays the target while the woods clump on today's woods and on steep, high ground and the
// fields on the flat, low, already-farmed ground. Nothing is a hard threshold, the cover stays fractional and its
// edges thin out, and the target's own broad pattern (a mountain belt, a marsh, the Mediterranean correction) is kept.
// The forest target is the land left over (not-bare less crops and
// grazing) scaled by the AD 1500 anthrome's woodland share (`rasterizeAnthrome1500`, from the same bundle's DGG
// shapefile + baseline CSV: woodland classes hold most forest, and the settled cropland, rangeland and village classes
// hold the coppice, wood-pasture and hedgerow timber the forest histories count as wood), capped by the
// potential-vegetation woody mask (`readWoodyMask`, no closed forest on steppe or semi-desert). On the Mediterranean
// belt, part 2's altitude/slope forest stands in place of HYDE's forest so Italy is not cut twice. The marshes are laid
// in on top. Without the HYDE grids, `cover1490` is part 2's correction exactly.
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
import { fromFile } from "geotiff";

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

/**
 * The AD 1500 land use of HYDE 3.2 (Klein Goldewijk et al. 2017), read from the Anthromes 12K bundle
 * (scripts/terrain/sources.json): the cropland and grazing fractions as 5-arc-minute grids (4320 x 2160), one band a
 * time step, stored as percentages with the ocean NaN. `readHyde1500` reads the AD 1500 band and turns it into
 * fractions 0..1 with the ocean 0; `resampleHydeToCover` then resamples the equirectangular grid onto the cover's
 * Miller grid and blurs it, so no 5-arc-minute cell edge survives.
 */

/** The 0-based band of AD 1500 in HYDE 3.2 (10k BCE-1 CE every 1000 y, 1-1700 CE every 100 y, then decadal/yearly). */
export const HYDE_BAND_1500 = 25;

/** The HYDE 3.2 grids at their native 5-arc-minute resolution: cropland and grazing as fractions 0..1, ocean 0. */
export interface Hyde1500 {
  crop: Float32Array;
  graze: Float32Array;
  w: number;
  h: number;
}

/** Reads the `band` (AD 1500 by default) of the HYDE cropland and grazing GeoTIFFs into fractions 0..1 (ocean NaN -> 0). */
export async function readHyde1500(cropFile: string, grazeFile: string, band = HYDE_BAND_1500): Promise<Hyde1500> {
  const cropImage = await (await fromFile(cropFile)).getImage();
  const grazeImage = await (await fromFile(grazeFile)).getImage();
  if (cropImage.getWidth() !== grazeImage.getWidth() || cropImage.getHeight() !== grazeImage.getHeight()) {
    throw new Error("HYDE cropland and grazing grids differ in size");
  }
  const [w, h] = [cropImage.getWidth(), cropImage.getHeight()];
  const frac = (data: Float32Array): Float32Array => {
    const out = new Float32Array(w * h);
    for (let i = 0; i < w * h; i++) {
      const v = data[i]!;
      out[i] = Number.isNaN(v) ? 0 : v / 100;
    }
    return out;
  };
  const [cropData] = (await cropImage.readRasters({ samples: [band] })) as unknown as [Float32Array];
  const [grazeData] = (await grazeImage.readRasters({ samples: [band] })) as unknown as [Float32Array];
  return { crop: frac(cropData), graze: frac(grazeData), w, h };
}

/** HYDE crop/pasture resampled onto the cover's Miller grid (fractions 0..1, sea 0). */
export interface HydeResampled {
  crop: Float32Array;
  graze: Float32Array;
  /** The AD 1500 anthrome's woodland closed-forest share (0..1), resampled to the cover grid. Absent = part 3's
   * "all land that is neither crop nor grazing is forest" (kept for the non-HYDE and old exports). */
  wood?: Float32Array;
  /** The potential-vegetation woody mask (0..1), resampled to the cover grid: the biome cap, so no closed forest
   * grows on steppe, semi-desert or tundra however the anthrome classes them. Absent = no biome cap. */
  woody?: Float32Array;
}

/**
 * A separable Gaussian blur over the W x H grid (wrapping east-west, clamped north-south). With `weight`, sums
 * `src * weight` instead of `src` (un-normalized), so `blur(src, .., weight) / blur(weight, ..)` is the weighted
 * mean — used to average over land only, so the sea's zeros never dilute the mean at the coast.
 */
export function blur(src: Float32Array, W: number, H: number, sigma: number, weight?: Float32Array): Float32Array {
  const radius = Math.max(1, Math.ceil(3 * sigma));
  const kernel = Float64Array.from({ length: 2 * radius + 1 }, (_, k) => Math.exp(-((k - radius) ** 2) / (2 * sigma * sigma)));
  const total = kernel.reduce((a, b) => a + b, 0);
  for (let k = 0; k < kernel.length; k++) kernel[k] = kernel[k]! / total;
  const rows = new Float32Array(W * H);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      let sum = 0;
      for (let k = -radius; k <= radius; k++) {
        const j = y * W + ((x + k + W) % W);
        sum += kernel[k + radius]! * (weight ? weight[j]! * src[j]! : src[j]!);
      }
      rows[y * W + x] = sum;
    }
  }
  const out = new Float32Array(W * H);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      let sum = 0;
      for (let k = -radius; k <= radius; k++) {
        const yy = Math.max(0, Math.min(H - 1, y + k));
        sum += kernel[k + radius]! * rows[yy * W + x]!;
      }
      out[y * W + x] = sum;
    }
  }
  return out;
}

/** Bilinear-resamples an equirectangular sw x sh grid onto the cover's Miller W x H grid. */
function resampleEquirect(src: Float32Array, sw: number, sh: number, W: number, H: number, latTop: number): Float32Array {
  const xs = Float64Array.from({ length: W }, (_, x) => ((((x + 0.5) / W) * sw - 0.5) % sw + sw) % sw);
  const ys = Float64Array.from({ length: H }, (_, y) => {
    const lat = unprojectLat(y + 0.5, W, H, latTop);
    return Math.max(0, Math.min(sh - 1.001, ((90 - lat) / 180) * sh - 0.5));
  });
  const out = new Float32Array(W * H);
  for (let y = 0; y < H; y++) {
    const fy = ys[y]!;
    const y0 = Math.floor(fy);
    const ty = fy - y0;
    const y1 = Math.min(sh - 1, y0 + 1);
    for (let x = 0; x < W; x++) {
      const fx = xs[x]!;
      const x0 = Math.floor(fx);
      const tx = fx - x0;
      const x1 = (x0 + 1) % sw;
      const top = src[y0 * sw + x0]! * (1 - tx) + src[y0 * sw + x1]! * tx;
      const bottom = src[y1 * sw + x0]! * (1 - tx) + src[y1 * sw + x1]! * tx;
      out[y * W + x] = top * (1 - ty) + bottom * ty;
    }
  }
  return out;
}

/** Resamples the HYDE grids onto the cover's Miller grid and blurs them, so no 5-arc-minute cell edge survives. */
export function resampleHydeToCover(hyde: Hyde1500, W: number, H: number, latTop: number, sigma = 6): HydeResampled {
  const crop = resampleEquirect(hyde.crop, hyde.w, hyde.h, W, H, latTop);
  const graze = resampleEquirect(hyde.graze, hyde.w, hyde.h, W, H, latTop);
  return { crop: blur(crop, W, H, sigma), graze: blur(graze, W, H, sigma) };
}

/**
 * The Anthromes 12K classes of AD 1500 (Ellis et al. 2021, `an12_dgg_baseline.csv`), and how much of a cell's land each
 * means is closed forest (the class codes and names are the bundle's own legend, `anthromes_12K_DGG_v1_map_legend`).
 * The woodland classes hold forest: residential woodlands are settled forest with fields, fallow and wood-pasture
 * cleared within them (only ~75% closed), populated woodlands a little more, remote woodlands more still, and wild
 * woodlands nearly whole — which is what keeps the Moscow forest zone from reading as 97% forest while the royal
 * forests of the Île-de-France still stand. The settled classes below (residential and populated croplands and
 * rangelands, the villages and settlements) are not open either: they held the coppice, wood-pasture and hedgerow
 * timber the national forest histories count as wood — residential rangelands were in large part wood-pasture (0.45),
 * residential rainfed croplands carried coppice and hedgerow (0.25), populated rangelands rather less (0.15), and so
 * on. Without those shares Bohemia's basin read 4% forest and the Île-de-France 12%, against the sources' 25-35% and
 * ~25% (the figures are the closed-forest share; the open field and fallow is drawn separately). The shares are held
 * against the 18 areas' sources by `npm run terrain:export`; where they cannot meet every one, it says so (Flanders
 * carries the same residential-rangeland class as Bohemia, so its wood-pasture is counted high against a polder
 * figure; the Konya steppe's few percent is shrubs, not closed forest, and the woody mask keeps it open). The
 * treeless, steppe, dryland and ice classes stay open (0), and the potential-vegetation woody mask still caps the
 * forest so no closed forest grows on steppe or semi-desert however a settled class is scored.
 */
export const ANTHROME_FOREST: Readonly<Record<number, number>> = {
  11: 0.03, // Urban
  12: 0.15, // Mixed settlements
  21: 0.03, // Rice villages
  22: 0.05, // Irrigated villages
  23: 0.15, // Rainfed villages
  24: 0.1, // Pastoral villages
  31: 0.05, // Residential irrigated croplands
  32: 0.25, // Residential rainfed croplands
  33: 0.12, // Populated croplands
  34: 0.05, // Remote croplands
  41: 0.45, // Residential rangelands
  42: 0.15, // Populated rangelands
  43: 0.1, // Remote rangelands
  51: 0.75, // Residential woodlands
  52: 0.82, // Populated woodlands
  53: 0.9, // Remote woodlands
  54: 0.0, // Inhabited treeless & barren lands
  61: 1.0, // Wild woodlands
  62: 0.0, // Wild treeless & barren lands
  63: 0.0, // Ice, uninhabited
};

/** A polygon (a DGG hexagon's ring in lon/lat) and the closed-forest share its AD 1500 anthrome class assigns it. */
export interface ForestRing {
  xs: number[];
  ys: number[];
  forest: number;
}

const pointInRing = (px: number, py: number, xs: number[], ys: number[]): boolean => {
  let inside = false;
  for (let a = 0, b = xs.length - 1; a < xs.length; b = a++) {
    if (ys[a]! > py !== ys[b]! > py && px < ((xs[b]! - xs[a]!) * (py - ys[a]!)) / (ys[b]! - ys[a]!) + xs[a]!) inside = !inside;
  }
  return inside;
};

/**
 * Rasterizes the woodland share of each ring onto the W x H equirectangular grid (the HYDE 5-arc-minute 4320 x 2160) by
 * point-in-polygon over each ring's bounding box. A later cell simply overwrites an earlier one, which is safe: the DGG
 * hexagons tile, so each cell centre falls in exactly one ring.
 */
export function rasterizeForestRings(rings: ForestRing[], W: number, H: number): Float32Array {
  const lon2x = (lon: number): number => ((lon + 180) / 360) * W;
  const lat2y = (lat: number): number => ((90 - lat) / 180) * H;
  const out = new Float32Array(W * H);
  for (const { xs, ys, forest } of rings) {
    let [minLon, maxLon, minLat, maxLat] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let k = 0; k < xs.length; k++) {
      minLon = Math.min(minLon, xs[k]!);
      maxLon = Math.max(maxLon, xs[k]!);
      minLat = Math.min(minLat, ys[k]!);
      maxLat = Math.max(maxLat, ys[k]!);
    }
    const x0 = Math.floor(lon2x(minLon));
    const x1 = Math.ceil(lon2x(maxLon));
    const y0 = Math.floor(lat2y(maxLat));
    const y1 = Math.ceil(lat2y(minLat));
    // A ring that crosses the antimeridian would wrap the whole grid; those are ocean, so skip them.
    if (x1 < x0 || x1 - x0 > 100) continue;
    for (let gy = Math.max(0, y0); gy <= Math.min(H - 1, y1); gy++) {
      const lat = 90 - ((gy + 0.5) / H) * 180;
      for (let gx = Math.max(0, x0); gx <= Math.min(W - 1, x1); gx++) {
        const lon = ((gx + 0.5) / W) * 360 - 180;
        if (pointInRing(lon, lat, xs, ys)) out[gy * W + gx] = forest;
      }
    }
  }
  return out;
}

/**
 * Rasterizes the AD 1500 anthrome woodland share from the Anthromes 12K DGG shapefile and baseline CSV onto the HYDE
 * 5-arc-minute grid. The CSV's rows and the shapefile's records are in the same order (verified), so record r takes its
 * class from CSV line r + 1 with no join.
 */
export function rasterizeAnthrome1500(shp: Buffer, csv: string, W = 4320, H = 2160): Float32Array {
  const lines = csv.split("\n");
  const rings: ForestRing[] = [];
  let off = 100; // the 100-byte .shp header
  let r = 0;
  while (off + 12 <= shp.length) {
    const contentLen = shp.readInt32BE(off + 4); // in 16-bit words
    const c = off + 8;
    const numParts = shp.readInt32LE(c + 36);
    const numPoints = shp.readInt32LE(c + 40);
    const ptsStart = c + 44 + numParts * 4;
    const xs: number[] = [];
    const ys: number[] = [];
    for (let p = 0; p < numPoints; p++) {
      xs.push(shp.readDoubleLE(ptsStart + p * 16));
      ys.push(shp.readDoubleLE(ptsStart + p * 16 + 8));
    }
    const cls = Number((lines[r + 1] ?? "").split(",")[26]);
    const forest = ANTHROME_FOREST[cls] ?? 0;
    if (forest > 0) rings.push({ xs, ys, forest });
    off = c + contentLen * 2;
    r++;
  }
  return rasterizeForestRings(rings, W, H);
}

/** Reads the Anthromes 12K potential-vegetation woody mask (`woody20.tif`, 5 arc-min, Int8: 1 woody, 0 treeless, -128
 * nodata/ocean) as a 0..1 Float32Array, the biome cap for forest. */
export async function readWoodyMask(tifPath: string): Promise<Float32Array> {
  const img = await (await fromFile(tifPath)).getImage();
  const [data] = (await img.readRasters()) as unknown as [ArrayLike<number>];
  const out = new Float32Array(data.length);
  for (let i = 0; i < data.length; i++) out[i] = data[i]! > 0 ? 1 : 0;
  return out;
}

/** Resamples a 5-arc-minute equirectangular field onto the cover's Miller grid and blurs it (no cell edge). */
export function resampleFieldToCover(field: Float32Array, sw: number, sh: number, W: number, H: number, latTop: number, sigma = 6): Float32Array {
  return blur(resampleEquirect(field, sw, sh, W, H, latTop), W, H, sigma);
}

/** A separable box blur (the mean over a (2r+1) x (2r+1) window) of `src`, wrapping east-west and clamped north-south,
 * by running sums so its cost is independent of `radius`. */
export function boxBlur(src: Uint8Array | Float32Array, W: number, H: number, radius: number, out?: Float32Array): Float32Array {
  const r = Math.max(1, radius);
  const N = W * H;
  const tmp = new Float32Array(N);
  const dst = out ?? new Float32Array(N);
  for (let y = 0; y < H; y++) {
    const row = y * W;
    let sum = 0;
    for (let k = -r; k <= r; k++) sum += src[row + ((((k % W) + W) % W) as number)]!;
    for (let x = 0; x < W; x++) {
      tmp[row + x] = sum;
      sum -= src[row + (((x - r) % W + W) % W)]!;
      sum += src[row + (((x + r + 1) % W + W) % W)]!;
    }
  }
  for (let x = 0; x < W; x++) {
    let sum = 0;
    for (let k = -r; k <= r; k++) sum += tmp[Math.max(0, Math.min(H - 1, k)) * W + x]!;
    for (let y = 0; y < H; y++) {
      dst[y * W + x] = sum;
      sum -= tmp[Math.max(0, Math.min(H - 1, y - r)) * W + x]!;
      sum += tmp[Math.max(0, Math.min(H - 1, y + r + 1)) * W + x]!;
    }
  }
  return dst;
}

/**
 * Lays the fine pattern over the 1500 target: the target (the AD 1500 share from HYDE/anthromes, already smooth at
 * the data's cell scale) says how much woods or fields a neighbourhood has, and the pattern — today's cover (`base`)
 * plus the "best ground" score (slope and altitude) — decides where within it. Each is turned into its deviation from
 * the local mean (over a smooth window of about the land-use data's own cell size) and added to the target, so the
 * local mean stays exactly the target while the cover clumps where the modern woods are and on steep, high ground
 * (fields on the flat, low, already-farmed ground). Nothing is a hard threshold: the pattern is a soft proportion,
 * the result is fractional cover, and its edges thin out rather than step. Keeping the target per pixel (not only its
 * window mean) is what lets the 1500 data's own pattern — a mountain belt, a marsh, the Mediterranean altitude
 * correction — survive; only its sub-window detail is handed to the fine pattern. The result never goes below 0 or
 * above the available land, and is measured over the land only, so the sea never dilutes it.
 */
export function placeByScore(
  target: Float32Array,
  score: Float32Array,
  base: Float32Array,
  avail: Float32Array,
  landMask: Float32Array,
  W: number,
  H: number,
  radius = 12,
  gain = 0.6,
): Float32Array {
  const N = W * H;
  const land = new Float32Array(N);
  for (let i = 0; i < N; i++) if (landMask[i]! > 0 && avail[i]! > 0.005) land[i] = 1;
  const count = boxBlur(land, W, H, radius);
  // The blurs are over land only: a sea pixel's stale cover (or the sea's zero) must not shift a coastal window's
  // mean. `target` is already 0 there.
  const baseLand = new Float32Array(N);
  const scoreLand = new Float32Array(N);
  for (let i = 0; i < N; i++) if (land[i] !== 0) { baseLand[i] = base[i]!; scoreLand[i] = score[i]!; }
  const baseSum = boxBlur(baseLand, W, H, radius);
  const scoreSum = boxBlur(scoreLand, W, H, radius);
  const targetSum = boxBlur(target, W, H, radius);
  const outSum = new Float32Array(N);
  const out = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    const c = count[i]!;
    if (c < 1e-9) continue;
    const dev = base[i]! - baseSum[i]! / c + 0.7 * (score[i]! - scoreSum[i]! / c);
    out[i] = Math.max(0, Math.min(avail[i]!, target[i]! + gain * dev));
  }
  // The clamp at 0 or at the available land can bias the local mean (a field too full, or an open pixel with no room
  // to shrink). A few uniform corrections restore each neighbourhood's target without touching the pattern.
  for (let iter = 0; iter < 6; iter++) {
    boxBlur(out, W, H, radius, outSum);
    let worst = 0;
    for (let i = 0; i < N; i++) {
      const c = count[i]!;
      if (c < 1e-9) continue;
      const r = (targetSum[i]! - outSum[i]!) / c;
      if (Math.abs(r) > worst) worst = Math.abs(r);
      out[i] = Math.max(0, Math.min(avail[i]!, out[i]! + r));
    }
    if (worst < 5e-4) break;
  }
  return out;
}

/**
 * The cover of 1490: the modern cover (r trees, g conifers' share of trees, b crops, a not-bare, each 0..255) with
 * (a) the AD 1500 cropland and grazing of HYDE 3.2 (`hyde`, resampled to the cover grid) applied everywhere, so the
 * crop and pasture totals per area match 1500 and the forest share follows from them; (b) over the Mediterranean
 * climate belt, the last century's reforestation and conifer plantations cut back by altitude and slope (terraces,
 * olives, vines and chestnut below about 1,000 m, beech and pasture above), weighted by a smooth field (latitude,
 * distance from the Mediterranean coast, and off the Atlantic) so it follows the land with no edge anywhere; and (c)
 * the marshes of 1490 laid in as open wet ground on top. The Mediterranean forest correction replaces HYDE's forest
 * there (not on top of it), so Italy's forest is not cut twice; elsewhere HYDE's forest (not-bare less crops and
 * grazing) is used. Without `hyde`, this is part 2's correction exactly.
 */
export function cover1490(
  cover: Float32Array,
  heights: Float32Array,
  land: Float32Array,
  W: number,
  H: number,
  latTop: number,
  marshes: Marsh[],
  hyde?: HydeResampled | null,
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

  // Without HYDE, part 2's single pass exactly (and fast): the Mediterranean altitude/slope forest correction and the
  // marshes, nothing else — the non-HYDE export keeps its memory and time profile.
  if (!hyde) {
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

  // --- With HYDE: the full 1490 cover. ---

  // The Mediterranean weight and the altitude/slope keep factors, per land pixel.
  const weight = new Float32Array(W * H);
  const keepTree = new Float32Array(W * H);
  const keepConifer = new Float32Array(W * H);
  for (let y = 0; y < H; y++) {
    const ly = y - sea.y0;
    const inBox = ly >= 0 && ly < sea.h;
    const latF = latW[y]!;
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (land[i]! <= 0) continue;
      const lx = x - sea.x0;
      const w = inBox && lx >= 0 && lx < sea.w ? latF * atlW[x]! * coastWeight(dSea[ly * sea.w + lx]!) : 0;
      weight[i] = w;
      const h = Math.max(0, heights[i]!);
      keepTree[i] = 1 - w * (1 - treeKeep(h, slope[i]!));
      keepConifer[i] = 1 - w * (1 - coniferKeep(h));
    }
  }

  // The modern cover as fractions: not-bare A, trees rM, conifer share gM, crops bM.
  const A = new Float32Array(W * H);
  const rM = new Float32Array(W * H);
  const gM = new Float32Array(W * H);
  const bM = new Float32Array(W * H);
  for (let i = 0; i < W * H; i++) {
    A[i] = cover[4 * i + 3]! / 255;
    rM[i] = cover[4 * i]! / 255;
    gM[i] = cover[4 * i + 1]! / 255;
    bM[i] = cover[4 * i + 2]! / 255;
  }

  // The smooth per-pixel targets of 1490 (how much crop and wood each neighbourhood has, before the fine pattern is
  // laid over them). The crop follows HYDE's cropland; the forest is the land left over (not-bare less crop and
  // grazing) scaled by the AD 1500 anthrome's woodland share (`wood`: the woodland classes hold most, the settled
  // cropland/rangeland/village classes the coppice and wood-pasture) and capped by the potential-vegetation woody mask
  // (`woody`, so no closed forest on steppe or semi-desert), with part 2's altitude/slope forest standing in its place
  // over the Mediterranean belt (blended by `weight`, so Italy is not cut twice). Without `wood`/`woody` this is part
  // 3's composition exactly.
  const cropTarget = new Float32Array(W * H);
  const forestTarget = new Float32Array(W * H);
  const woodF = hyde.wood;
  const woodyF = hyde.woody;
  for (let i = 0; i < W * H; i++) {
    if (land[i]! <= 0) continue;
    const cropT = Math.min(hyde.crop[i]!, A[i]!);
    const grazeT = Math.min(hyde.graze[i]!, Math.max(0, A[i]! - cropT));
    const forestH = Math.max(0, A[i]! - cropT - grazeT);
    cropTarget[i] = cropT;
    const forest1490 = forestH * (woodF ? woodF[i]! : 1) * (woodyF ? woodyF[i]! : 1);
    const ft = (1 - weight[i]!) * forest1490 + weight[i]! * (rM[i]! * keepTree[i]!);
    forestTarget[i] = Math.max(0, Math.min(A[i]! - cropT, ft));
  }

  // The fine pattern decides where those totals sit (P-40 part 5). The crop is placed on the flattest, lowest, best
  // (already-farmed) ground first, and the forest on the most wooded ground — the modern cover's trees first, then
  // steep and high ground (farmers cleared the flat, low, valley and near-town land first, so that ground gives up its
  // woods first and the steep and high ground keeps or regains them). Each base is today's cover (its fields or its
  // woods); `placeByScore` shifts its local mean to the 1500 target in a smooth window, taking cover off the worst
  // ground first or adding it to the best, by a soft proportional amount, so the modern shapes stay and no edge reads
  // as a step. The score is the modern share (weight 1) plus slope and altitude (weight 0.4 each, divided by 1.8), so
  // a modern forest pixel is the last to lose its woods and steep, high open ground is the first to regain them
  // (crops the mirror: the flat, low, already-farmed ground is the last to lose its fields).
  const slopeNorm = new Float32Array(W * H);
  const altNorm = new Float32Array(W * H);
  const cropScore = new Float32Array(W * H);
  const forestScore = new Float32Array(W * H);
  for (let i = 0; i < W * H; i++) {
    if (land[i]! <= 0) continue;
    const sn = Math.min(1, slope[i]! / 0.25);
    const an = Math.min(1, Math.max(0, heights[i]!) / 2000);
    slopeNorm[i] = sn;
    altNorm[i] = an;
    cropScore[i] = Math.min(1, (bM[i]! + 0.4 * (1 - sn) + 0.4 * (1 - an)) / 1.8);
    forestScore[i] = Math.min(1, (rM[i]! + 0.4 * sn + 0.4 * an) / 1.8);
  }
  const cropF = placeByScore(cropTarget, cropScore, bM, A, land, W, H);
  const availForest = new Float32Array(W * H);
  for (let i = 0; i < W * H; i++) availForest[i] = Math.max(0, A[i]! - cropF[i]!);
  const forestF = placeByScore(forestTarget, forestScore, rM, availForest, land, W, H);

  // Assemble: r trees, g conifer share of trees, b crops, a not-bare; the marshes laid in as open wet ground on top.
  const out = cover.slice();
  for (let i = 0; i < W * H; i++) {
    if (land[i]! <= 0) continue;
    const m = marsh[i]!;
    let r = forestF[i]!;
    let b = cropF[i]!;
    let g = gM[i]! * keepConifer[i]!;
    let a = A[i]!;
    if (m > 0) {
      r *= 1 - m;
      b *= 1 - m;
      g *= 1 - m;
      a = a * (1 - m) + m;
    }
    out[4 * i] = r * 255;
    out[4 * i + 1] = g * 255;
    out[4 * i + 2] = b * 255;
    out[4 * i + 3] = a * 255;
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
  /** The forest share the literature gives for c. 1500, printed beside the area so the cover can be held against it. */
  literature?: string;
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
  { name: "Ile-de-France", west: 1.8, east: 3.2, south: 48.4, north: 49.2, literature: "~25% (France 25-30% wooded c. 1500; royal forests)" },
  { name: "Flanders", west: 2.6, east: 4.5, south: 50.6, north: 51.4, literature: "~5% (densely farmed, nearly deforested)" },
  { name: "Bohemian basin", west: 13.8, east: 15.8, south: 49.6, north: 50.8, literature: "~25-35% (Bohemia ~40% overall)" },
  { name: "Hungarian plain", west: 19.0, east: 21.0, south: 46.5, north: 48.0, literature: "~15-25% (puszta, gallery woods)" },
  { name: "Castilian Meseta", west: -4.5, east: -2.0, south: 40.5, north: 42.0, literature: "~15-25% (Mesta sheep country, dehesa)" },
  { name: "Konya plain", west: 32.0, east: 34.0, south: 37.0, north: 38.5, literature: "~5-10% (steppe)" },
  { name: "Moscow region", west: 37.0, east: 38.0, south: 55.2, north: 56.2, literature: "~70-80% (mixed forest zone)" },
];

/** The mean of a field over land in an area's box (and its height band, if any) — the HYDE crop/grazing figure for
 * the report, so the cover's crop can be held against the source. */
export function areaMean(
  field: Float32Array,
  heights: Float32Array,
  land: Float32Array,
  W: number,
  H: number,
  latTop: number,
  area: Area,
): number {
  const x0 = Math.max(0, Math.floor(projectX(area.west, W)));
  const x1 = Math.min(W - 1, Math.ceil(projectX(area.east, W)));
  const y0 = Math.max(0, Math.floor(projectY(area.north, W, H, latTop)));
  const y1 = Math.min(H - 1, Math.ceil(projectY(area.south, W, H, latTop)));
  let [sum, n] = [0, 0];
  for (let y = y0; y <= y1; y++) {
    for (let x = x0; x <= x1; x++) {
      const i = y * W + x;
      if (land[i]! <= 0) continue;
      const h = heights[i]!;
      if (area.minHeight !== undefined && h < area.minHeight) continue;
      if (area.maxHeight !== undefined && h > area.maxHeight) continue;
      sum += field[i]!;
      n++;
    }
  }
  return n ? sum / n : 0;
}

/** A window for the fine-pattern check (P-40 part 5): the 1490 forest should stay correlated with the modern forest
 * where the share is similar, and the share of the forest on steep slopes should rise where the 1500 data clears the
 * low, flat ground. */
export interface PatternWindow {
  name: string;
  west: number;
  east: number;
  south: number;
  north: number;
}

/** The five windows the brief names for the fine-pattern check. */
export const PATTERN_WINDOWS: PatternWindow[] = [
  { name: "Mugello", west: 11.0, east: 11.6, south: 43.8, north: 44.15 },
  { name: "Vosges", west: 6.5, east: 7.5, south: 47.8, north: 48.6 },
  { name: "Bohemian forest edge", west: 13.0, east: 14.0, south: 48.6, north: 49.6 },
  { name: "Apennines above Bologna", west: 10.8, east: 11.6, south: 44.0, north: 44.5 },
  { name: "Ardennes", west: 4.5, east: 6.0, south: 49.5, north: 50.5 },
];

/** Per-window fine-pattern figures: the Pearson correlation of the 1490 forest with the modern forest, and the share
 * of the forest standing on slopes of at least `steep` (m/m) before and after. */
export interface PatternStats {
  name: string;
  corr: number;
  /** Share of the forest on slopes of at least 15% (m/m, the real grade at the terrain's pixel spacing). */
  steepBefore: number;
  steepAfter: number;
  /** The same at 10%: at a 2 km cell a 15% grade is near the top of the distribution, so 10% shows the shift. */
  gentleBefore: number;
  gentleAfter: number;
  /** The window's forest share, modern and 1490, so the correlation can be read against how much the share moved. */
  forestBefore: number;
  forestAfter: number;
}

/**
 * The true ground grade (m/m) at each terrain pixel: the central height difference over the two pixels' real spacing,
 * which narrows with the latitude (the terrain grid's east-west pixel is 2,446 m at the equator, its north-south
 * pixel 2,446 m at the equator in Miller's stretched latitude). This is the slope the terrain shader shades by, so the
 * fine-pattern check's "15%" means a real 15% hillside, not `slopeField`'s approximate 2 km grade.
 */
export function terrainGrade(heights: Float32Array, W: number, H: number, latTop: number): Float32Array {
  const g = new Float32Array(W * H);
  for (let y = 1; y < H - 1; y++) {
    const lat = unprojectLat(y + 0.5, W, H, latTop);
    const pxEast = 2446 * Math.cos(lat * RAD);
    const pxSouth = 2446 * Math.cos(0.8 * lat * RAD);
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (heights[i]! <= 0) continue;
      const dx = heights[y * W + ((x + 1) % W)]! - heights[y * W + ((x + W - 1) % W)]!;
      const dy = heights[i + W]! - heights[i - W]!;
      g[i] = Math.hypot(dx / pxEast, dy / pxSouth) / 2;
    }
  }
  return g;
}

/** The fine-pattern check over the named windows: correlation (should stay high where the share is similar, so the
 * 1490 woods keep the modern woods' shapes) and the steep-slope share of the forest before and after (should rise
 * where the 1500 data clears the flat ground and keeps the steep). */
export function forestPatternCheck(
  coverBefore: Float32Array,
  coverAfter: Float32Array,
  heights: Float32Array,
  land: Float32Array,
  W: number,
  H: number,
  latTop: number,
  windows: PatternWindow[] = PATTERN_WINDOWS,
  steep = 0.15,
): PatternStats[] {
  const landHeights = new Float32Array(W * H);
  for (let i = 0; i < W * H; i++) landHeights[i] = land[i]! > 0 ? Math.max(0, heights[i]!) : 0;
  const slope = terrainGrade(landHeights, W, H, latTop);
  return windows.map((win) => {
    const x0 = Math.max(0, Math.floor(projectX(win.west, W)));
    const x1 = Math.min(W - 1, Math.ceil(projectX(win.east, W)));
    const y0 = Math.max(0, Math.floor(projectY(win.north, W, H, latTop)));
    const y1 = Math.min(H - 1, Math.ceil(projectY(win.south, W, H, latTop)));
    let n = 0;
    let sx = 0;
    let sy = 0;
    let sxx = 0;
    let syy = 0;
    let sxy = 0;
    let steepBeforeN = 0;
    let steepBeforeD = 0;
    let steepAfterN = 0;
    let steepAfterD = 0;
    let gentleBeforeN = 0;
    let gentleAfterN = 0;
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * W + x;
        if (land[i]! <= 0) continue;
        const b = coverBefore[4 * i]! / 255;
        const a = coverAfter[4 * i]! / 255;
        n++;
        sx += b;
        sy += a;
        sxx += b * b;
        syy += a * a;
        sxy += b * a;
        if (slope[i]! >= steep) {
          steepBeforeN += b;
          steepAfterN += a;
        }
        if (slope[i]! >= 0.1) {
          gentleBeforeN += b;
          gentleAfterN += a;
        }
        steepBeforeD += b;
        steepAfterD += a;
      }
    }
    if (!n) return { name: win.name, corr: 0, steepBefore: 0, steepAfter: 0, gentleBefore: 0, gentleAfter: 0, forestBefore: 0, forestAfter: 0 };
    const cov = sxy - (sx * sy) / n;
    const vx = sxx - (sx * sx) / n;
    const vy = syy - (sy * sy) / n;
    const corr = vx > 1e-9 && vy > 1e-9 ? cov / Math.sqrt(vx * vy) : 0;
    return {
      name: win.name,
      corr,
      steepBefore: steepBeforeD > 0 ? steepBeforeN / steepBeforeD : 0,
      steepAfter: steepAfterD > 0 ? steepAfterN / steepAfterD : 0,
      gentleBefore: steepBeforeD > 0 ? gentleBeforeN / steepBeforeD : 0,
      gentleAfter: steepAfterD > 0 ? gentleAfterN / steepAfterD : 0,
      forestBefore: sx / n,
      forestAfter: sy / n,
    };
  });
}
