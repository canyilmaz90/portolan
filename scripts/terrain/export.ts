// The terrain Godot draws up close, on a grid DETAIL times finer than the map's (Miller cylindrical, the map 8192 x
// 4096 as scripts/map/export.ts, the terrain 16384 x 8192: the user, 16 November, to see the land up close):
//
//   npm run terrain:export
//
// Reads the raw rasters in data/raw/terrain (as scripts/terrain/build.ts does) and the map export's county image,
// coast and lakes, and writes godot/data/terrain/:
//   height.i16.zst whole metres as little-endian 16-bit integers, row-major from the top, each the difference from
//                  the pixel before it in its row (the first of a row as it is): land's height, 0 at sea, and a lake's
//                  surface over the whole lake. Near the shore the land is eased down to the water it meets, so the
//                  drawn shore (where the coast field crosses 0) lies at the water's edge.
//   relief.i16.zst the ground as Godot raises it, packed as the heights, at the map's size however fine the terrain:
//                  the heights' broad swell with their ridges and valleys over it, high ground pressed down, no
//                  slope steeper than the camera looks down, and level along every shore (the land within two pixels
//                  of the water lies at the water's level), so that coasts, lakes, borders and rivers keep their
//                  shapes on it.
//   depth.webp     a quarter of the terrain's size: the sea's depth, as 255 x sqrt(metres / MAX_DEPTH_M) (grey).
//   ground.webp    the land's colors from space: NASA's Blue Marble Next Generation for July 2004 (Reto Stöckli,
//                  NASA Earth Observatory; public domain), without its water (today's reservoirs and shrunken lakes
//                  among it) or today's built-up areas (masked from LC100 and inpainted from surrounding farmland),
//                  spread out over the water and over land the source shows as water.
//   cover.webp     red the share of the land under trees, green the share of the trees that are conifers, blue the
//                  share under crops, alpha the share that isn't bare or sparsely grown (Copernicus land cover,
//                  scripts/terrain/cover.ts). Alpha is that way round so that only deserts are transparent: an
//                  encoder may change the colors under transparent pixels.
//   lakes.json     each lake's surface in metres, in the shapes file's order of lakes.
//   lake_class.r8.zst  one class for each whole lake (P-37): 255 x how much a mountain lake it is, from the high
//                  ground that stands around the lake, 0 for the plain's silty lakes and everywhere not a lake. The
//                  terrain shader colours a lake's water by it, so a lake is never two kinds of water.
//   terrain.json   how many times finer than the map the terrain is ({detail}), the relief's cell in map pixels
//                  ({reliefCell}) and how high it stands ({reliefScale}: world units a metre), for Godot to read it by.
// Each terrain pixel is the mean of 3 x 3 samples of the sources (a minute of arc each, about 1.3 per terrain pixel at
// the equator at a DETAIL of 2). ground.webp and cover.webp are a pixel or two narrower than the terrain at 16384
// (WebP's limit); Godot reads them by place.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { constants, zstdCompressSync, zstdDecompressSync } from "node:zlib";
import { fromFile } from "geotiff";
import sharp from "sharp";
import { CoastGrid } from "../map/coast.ts";
import { slug } from "../map/lib.ts";
import { LAKE_RULES, OUT_DIR, OUT_TOPO, ROOT } from "../map/paths.ts";
import { coverGrid, WATER_UNKNOWN } from "./cover.ts";
import { INPAINT_FILL, INPAINT_SKIP, inpaintGrid, landSourceWeight, URBAN_MASK } from "./inpaint.ts";

const RAW = join(ROOT, "data/raw/terrain");
const MAP = join(ROOT, "godot/data/map");
const OUT = join(ROOT, "godot/data/terrain");
/** The sources' grid: a minute of arc a cell, from 180°W and 90°N. */
const [SW, SH] = [21600, 10800];

interface Table {
  image: { file: string; width: number; height: number; latTop: number };
  coast: { file: string; width?: number; height?: number; zero: number; stepsPerPixel: number };
}
const table = JSON.parse(readFileSync(join(MAP, "counties.json"), "utf8")) as Table;
/** How many times finer than the map's pixels the terrain is (TERRAIN_DETAIL, 2 unless set: the sources' grid is a
 * minute of arc, 21,600 across, so up to 2 adds detail). Every length below in pixels is in the terrain's. */
const DETAIL = Number(process.env.TERRAIN_DETAIL ?? 2);
const { width: MW, height: MH, latTop } = table.image;
const [W, H] = [MW * DETAIL, MH * DETAIL];
const coastW = table.coast.width ?? MW;
const coastH = table.coast.height ?? MH;
const unpack = (file: string, bytes: number): Buffer => {
  const out = zstdDecompressSync(readFileSync(file));
  if (out.length !== bytes) throw new Error(`${file}: ${out.length} bytes, expected ${bytes}`);
  return out;
};
const asU16 = (b: Buffer): Uint16Array => new Uint16Array(b.buffer, b.byteOffset, b.length / 2);
const coastBytes = unpack(join(MAP, table.coast.file), coastW * coastH);
const coastGrid = new CoastGrid(coastBytes, coastW, coastH, MW, MH, table.coast.zero, table.coast.stepsPerPixel);
/** Signed distance to the shore in terrain pixels, positive on land (from the smooth coast field). */
const coastField = new Float32Array(W * H);
for (let y = 0; y < H; y++) {
  const my = (y + 0.5) / DETAIL;
  const row = y * W;
  for (let x = 0; x < W; x++) {
    coastField[row + x] = DETAIL * coastGrid.signed((x + 0.5) / DETAIL, my);
  }
}
const coast = (i: number): number => coastField[i]!;

// Lake ids at the coast's resolution (matching W x H at DETAIL = 2); propagated across smoothed lake fringes so
// every water pixel of an elevated lake keeps its lake's surface height.
const rawLakesBuf = zstdDecompressSync(readFileSync(join(OUT_DIR, "lake_ids.r16.zst")));
const rawLakes = asU16(rawLakesBuf);
const lakes = new Uint16Array(W * H);
if (rawLakes.length === W * H) {
  lakes.set(rawLakes);
} else {
  const lw = Math.round(Math.sqrt((rawLakes.length * MW) / MH));
  const lh = Math.round(rawLakes.length / lw);
  for (let y = 0; y < H; y++) {
    const sy = Math.min(lh - 1, Math.floor((y * lh) / H));
    for (let x = 0; x < W; x++) lakes[y * W + x] = rawLakes[sy * lw + Math.floor((x * lw) / W)]!;
  }
}
const lakeOf = new Uint16Array(W * H);
let lakeFrontier: number[] = [];
for (let i = 0; i < W * H; i++) {
  if (coast(i) <= 0 && lakes[i]! > 0) {
    lakeOf[i] = lakes[i]!;
    lakeFrontier.push(i);
  }
}
for (let step = 0; step < 3 && lakeFrontier.length > 0; step++) {
  const next: number[] = [];
  for (const i of lakeFrontier) {
    const x = i % W;
    const id = lakeOf[i]!;
    for (const j of [i - x + ((x + 1) % W), i - x + ((x + W - 1) % W), i - W, i + W]) {
      if (j < 0 || j >= W * H || lakeOf[j] !== 0 || coast(j) > 0) continue;
      lakeOf[j] = id;
      next.push(j);
    }
  }
  lakeFrontier = next;
}

// --- Sampling ----------------------------------------------------------------------------------------------------

const RAD = Math.PI / 180;
const miller = (lat: number): number => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * RAD));
const SCALE = W / (2 * Math.PI);
const Y_TOP = miller(latTop);
/** Samples per map pixel along each axis. */
const SUB = 3;

/**
 * A source raster on the sources' grid (sw x sh, any multiple of the minute grid) resampled to a w x h map: each
 * map pixel the mean of SUB x SUB bilinear samples, per channel. Wraps east-west.
 */
function resample(src: ArrayLike<number>, channels: number, sw: number, sh: number, w: number, h: number): Float32Array {
  const xs = Float64Array.from({ length: w * SUB }, (_, k) => ((k + 0.5) / (w * SUB)) * sw - 0.5);
  const ys = Float64Array.from({ length: h * SUB }, (_, k) => {
    const lat = (2.5 * Math.atan(Math.exp(0.8 * (Y_TOP - ((k + 0.5) / SUB) * (H / h) / SCALE))) - 0.625 * Math.PI) / RAD;
    return Math.max(0, Math.min(sh - 1.001, ((90 - lat) / 180) * sh - 0.5));
  });
  const out = new Float32Array(w * h * channels);
  const sum = new Float64Array(channels);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      sum.fill(0);
      for (let j = 0; j < SUB; j++) {
        const fy = ys[y * SUB + j]!;
        const y0 = Math.floor(fy);
        const ty = fy - y0;
        for (let i = 0; i < SUB; i++) {
          const fx = xs[x * SUB + i]!;
          const x0 = Math.floor(fx);
          const tx = fx - x0;
          const a = ((x0 + sw) % sw) + y0 * sw;
          const b = ((x0 + 1) % sw) + y0 * sw;
          for (let c = 0; c < channels; c++) {
            const top = src[a * channels + c]! * (1 - tx) + src[b * channels + c]! * tx;
            const bottom = src[(a + sw) * channels + c]! * (1 - tx) + src[(b + sw) * channels + c]! * tx;
            sum[c]! += top * (1 - ty) + bottom * ty;
          }
        }
      }
      for (let c = 0; c < channels; c++) out[(y * w + x) * channels + c] = sum[c]! / (SUB * SUB);
    }
  }
  return out;
}

const time = (label: string, t0: number) => console.log(`${label} in ${((performance.now() - t0) / 1000).toFixed(1)} s`);

// --- Heights -----------------------------------------------------------------------------------------------------

let t0 = performance.now();
const etopoImage = await (await fromFile(join(RAW, "ETOPO_2022_v1_60s_N90W180_surface.tif"))).getImage();
if (etopoImage.getWidth() !== SW || etopoImage.getHeight() !== SH) throw new Error("ETOPO isn't a minute-of-arc grid");
const etopo = resample((await etopoImage.readRasters({ interleave: true })) as unknown as ArrayLike<number>, 1, SW, SH, W, H);
time("heights resampled", t0);

/** Pixels over which land eases down to the water it meets, and the least it rises per pixel from the shore (m). */
const EASE_PX = 2 * DETAIL;
const SHORE_RISE_M = 10 / DETAIL;

// Each lake's surface: a low quantile of the land along its shore (the water itself may carry its bed).
const lakeCount = lakes.reduce((m, v) => Math.max(m, v), 0);
const shores: number[][] = Array.from({ length: lakeCount + 1 }, () => []);
for (let y = 1; y < H - 1; y++) {
  for (let x = 0; x < W; x++) {
    const i = y * W + x;
    if (coast(i) <= 0) continue;
    for (const j of [y * W + ((x + 1) % W), y * W + ((x + W - 1) % W), i - W, i + W]) {
      if (lakeOf[j]! > 0) shores[lakeOf[j]!]!.push(etopo[i]!);
    }
  }
}
const lakeLevels = shores.map((s) => {
  if (s.length === 0) return 0;
  s.sort((a, b) => a - b);
  return Math.round(s[Math.floor(s.length * 0.25)]!);
});
lakeLevels[0] = 0;

// A hand-kept lake can have a surveyed historical surface. ETOPO's minute-of-arc ground around a drained basin can
// stand far above its old water (especially the Fucine's mountains and Bientina's very shallow plain).
const historicRules = (JSON.parse(readFileSync(LAKE_RULES, "utf8")) as { historic: { name: string; surfaceMetres?: number }[] }).historic;
if (historicRules.some((lake) => lake.surfaceMetres !== undefined)) {
  const topo = JSON.parse(readFileSync(OUT_TOPO("max"), "utf8")) as { objects: { lakes: { geometries: { properties: { id: string } }[] } } };
  const ids = topo.objects.lakes.geometries.map((g) => g.properties.id);
  for (const lake of historicRules) {
    if (lake.surfaceMetres === undefined) continue;
    const at = ids.indexOf(slug(lake.name));
    if (at < 0) throw new Error(`${lake.name}: no finest-detail lake for its historical surface`);
    lakeLevels[at + 1] = lake.surfaceMetres;
  }
}

// The level of the water each pixel is, or (for land within EASE_PX + 1 of the shore) meets: the sea's 0 or a lake's
// surface, carried in from the water breadth first.
const level = new Float32Array(W * H);
const reached = new Uint8Array(W * H);
let frontier: number[] = [];
for (let i = 0; i < W * H; i++) {
  if (coast(i) > 0) continue;
  level[i] = lakeLevels[lakeOf[i]!]!;
  reached[i] = 1;
  frontier.push(i);
}
for (let step = 0; step <= EASE_PX; step++) {
  const next: number[] = [];
  for (const i of frontier) {
    const x = i % W;
    for (const j of [i - x + ((x + 1) % W), i - x + ((x + W - 1) % W), i - W, i + W]) {
      if (j < 0 || j >= W * H || reached[j]) continue;
      reached[j] = 1;
      level[j] = level[i]!;
      next.push(j);
    }
  }
  frontier = next;
}

/** The depth that counts as the deep sea. */
const MAX_DEPTH_M = 6000;

const smoothstep = (a: number, b: number, v: number): number => {
  const t = Math.max(0, Math.min(1, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const height = new Int16Array(W * H);
const seaDepth = new Float32Array(W * H);
for (let i = 0; i < W * H; i++) {
  const d = coast(i);
  const e = etopo[i]!;
  if (d > 0) {
    height[i] = Math.round(d >= EASE_PX ? e : level[i]! + Math.max(SHORE_RISE_M * d, (e - level[i]!) * smoothstep(0, EASE_PX, d)));
  } else if (lakeOf[i]! > 0) {
    height[i] = level[i]!;
  } else {
    // The sea's depth, at least a little deeper away from the shore wherever the source has land.
    seaDepth[i] = Math.max(-e, SHORE_RISE_M * Math.max(0.1, -d));
  }
}

// --- The lakes' class --------------------------------------------------------------------------------------------
// A lake is one water (P-37): whether it is a mountain lake or a plain one is decided for the whole lake at once
// from the land that stands around it, never per pixel — Garda's south end reaches the Po plain, and there the relief
// under the pixel would make it silty while its north stays a deep blue-green. For each lake the land's height five
// map pixels around its outline (a high quantile, so its own low end does not outvote its mountains) reads how far
// the ground rises above the lake's surface; a lake high in the mountains is one whatever stands around it.
const LAKE_CLASS_REACH = 5 * DETAIL;
const LAKE_RISE_LOW_M = 250;
const LAKE_RISE_HIGH_M = 600;
const LAKE_ALPINE_LOW_M = 1200;
const LAKE_ALPINE_HIGH_M = 2000;
/** How much of a mountain lake each lake is: 0 the plain's silty green, 1 a clear deep blue-green. */
const lakeClass = new Float32Array(lakeCount + 1);
{
  type Box = { x0: number; x1: number; y0: number; y1: number };
  const boxes: (Box | null)[] = new Array<Box | null>(lakeCount + 1).fill(null);
  for (let y = 0; y < H; y++) {
    const row = y * W;
    for (let x = 0; x < W; x++) {
      const id = lakeOf[row + x]!;
      if (id === 0) continue;
      const b = boxes[id];
      if (!b) boxes[id] = { x0: x, x1: x, y0: y, y1: y };
      else {
        if (x < b.x0) b.x0 = x;
        if (x > b.x1) b.x1 = x;
        if (y < b.y0) b.y0 = y;
        if (y > b.y1) b.y1 = y;
      }
    }
  }
  for (let id = 1; id <= lakeCount; id++) {
    const b = boxes[id];
    if (!b) continue;
    const land: number[] = [];
    const y0 = Math.max(0, b.y0 - LAKE_CLASS_REACH);
    const y1 = Math.min(H - 1, b.y1 + LAKE_CLASS_REACH);
    for (let y = y0; y <= y1; y++) {
      const row = y * W;
      for (let x = b.x0 - LAKE_CLASS_REACH; x <= b.x1 + LAKE_CLASS_REACH; x++) {
        const i = row + (((x % W) + W) % W);
        if (coast(i) > 0 && height[i]! > 1) land.push(height[i]!);
      }
    }
    if (land.length === 0) continue;
    land.sort((a, b) => a - b);
    const rise = land[Math.floor(land.length * 0.9)]! - lakeLevels[id]!;
    lakeClass[id] = Math.max(
      smoothstep(LAKE_RISE_LOW_M, LAKE_RISE_HIGH_M, rise),
      smoothstep(LAKE_ALPINE_LOW_M, LAKE_ALPINE_HIGH_M, lakeLevels[id]!),
    );
  }
}

// The lakes' class on the map's own grid, a byte a pixel: a map pixel takes its lake's class if any of the terrain's
// finer pixels in it is that lake's water (so a lake whose arm is a pixel wide keeps its class), 0 everywhere else.
const lakeClassMap = (): Uint8Array => {
  const cls = new Uint8Array(MW * MH);
  const wet = new Uint8Array(MW * MH);
  for (let y = 0; y < MH; y++) {
    for (let x = 0; x < MW; x++) {
      let most = 0;
      for (let j = 0; j < DETAIL; j++) {
        for (let i = 0; i < DETAIL; i++) {
          const id = lakeOf[(DETAIL * y + j) * W + DETAIL * x + i]!;
          if (id !== 0) {
            wet[y * MW + x] = 1;
            // 1 for a lake of the plain (the silty water), up to 255 for a mountain lake; 0 is no lake at all, so a
            // river's mouth can tell a lake from the sea without a second guess at the water's height.
            most = Math.max(most, 1 + Math.round(lakeClass[id]! * 254));
          }
        }
      }
      cls[y * MW + x] = most;
    }
  }
  // Each lake's class is carried a couple of map pixels onto the land around it (never over another lake's water), so
  // that a lake only a pixel or two wide reads its own class through the texture's filtering instead of blending it
  // away with the land's 0, and its shore stays soft.
  for (let pass = 0; pass < 2; pass++) {
    const prev = cls.slice();
    for (let y = 0; y < MH; y++) {
      for (let x = 0; x < MW; x++) {
        const i = y * MW + x;
        if (wet[i]) continue;
        let most = prev[i]!;
        for (let j = -1; j <= 1; j++) {
          const yy = y + j;
          if (yy < 0 || yy >= MH) continue;
          for (let k = -1; k <= 1; k++) most = Math.max(most, prev[yy * MW + (((x + k) % MW) + MW) % MW]!);
        }
        cls[i] = most;
      }
    }
  }
  return cls;
};
mkdirSync(OUT, { recursive: true });
const classPacked = zstdCompressSync(Buffer.from(lakeClassMap().buffer), { params: { [constants.ZSTD_c_compressionLevel]: 19 } });
writeFileSync(join(OUT, "lake_class.r8.zst"), classPacked);
// --lake-class-only: only the class raster (after the heights it needs), for trying its rules without the minutes the
// rest takes.
if (process.env.LAKE_CLASS_ONLY || process.argv.includes("--lake-class-only")) {
  console.log(`lake class ${(classPacked.length / 1024).toFixed(0)} KB`);
  process.exit(0);
}

// --- Relief ------------------------------------------------------------------------------------------------------

// The ground Godot raises (19 November; the user: "Reliefs also not looking good, they're so flat that most of the time
// I cannot say it's a mountain"). Its broad swell (the heights smoothed over RELIEF_SIGMA_PX), and over it their ridges
// and valleys down to RELIEF_FINE_PX (Paradox found its mountains read best "zoomed in" once eroded detail was in
// them; cartographers raise broad, low relief more than steep mountains): the swell at RELIEF_SCALE, the detail as it
// is, and then no slope steeper than RELIEF_STEEPEST in the world Godot draws, the peaks cut down to it (the camera
// looks down at no less than 35 degrees, so a slope that steep never hides what lies behind it, and lines drawn over
// the ground keep their shapes). High ground is pressed down (relieved), so that hills show beside the Alps and the
// Alps beside Tibet: a height h stands as RELIEF_KNEE_M x (1 - exp(-h / RELIEF_KNEE_M)), 850 m for 1,000, 1,900 for
// 3,000, 2,400 for 5,000. Level at the water: the land within RELIEF_SHORE_PX of a shore lies at its water's level and
// rises from there over RELIEF_EASE_PX. A cell of the map's pixel. These in the map's pixels, times DETAIL.
const RELIEF_SIGMA_PX = 2.5 * DETAIL;
const RELIEF_FINE_PX = 0.6 * DETAIL;
const RELIEF_KNEE_M = 4000;
const RELIEF_SHORE_PX = 2 * DETAIL;
const RELIEF_EASE_PX = 8 * DETAIL;
/** World units a metre (map pixels: main.gd raises the ground by it, from terrain.json). */
const RELIEF_SCALE = 0.0045;
/** The steepest slope of the relief as drawn: tan 30 degrees. */
const RELIEF_STEEPEST = Math.tan((50 * Math.PI) / 180);
/** How much of the ridges and valleys finer than the swell is kept. */
const RELIEF_DETAIL = 1;
/** Terrain pixels a cell of the relief (one of the map's). */
const RELIEF_CELL = DETAIL;

/** A Gaussian blur of `src` (wrapping east-west), each value weighed by `weight` (all 1 without it). */
function blur(src: Float32Array, sigma: number, weight?: Uint8Array): Float32Array {
  const radius = Math.ceil(3 * sigma);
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
      for (let k = -radius; k <= radius; k++) sum += kernel[k + radius]! * rows[Math.max(0, Math.min(H - 1, y + k)) * W + x]!;
      out[y * W + x] = sum;
    }
  }
  return out;
}

t0 = performance.now();
const surface = new Float32Array(W * H);
for (let i = 0; i < W * H; i++) surface[i] = RELIEF_KNEE_M * (1 - Math.exp(-Math.max(height[i]!, 0) / RELIEF_KNEE_M));
const wet = new Uint8Array(W * H);
for (let i = 0; i < W * H; i++) wet[i] = coast(i) <= 0 ? 1 : 0;
const broad = blur(surface, RELIEF_SIGMA_PX);
const fine = blur(surface, RELIEF_FINE_PX);
const smooth = new Float32Array(W * H);
for (let i = 0; i < W * H; i++) smooth[i] = broad[i]! + RELIEF_DETAIL * (fine[i]! - broad[i]!);
// The level of the waters near each pixel: their levels' mean, the nearer the heavier, so that between two waters of
// different levels the ground passes from one to the other without a step.
const waterLevels = blur(surface, RELIEF_EASE_PX / 3, wet);
const waterShare = blur(Float32Array.from(wet), RELIEF_EASE_PX / 3);
const relief = new Float32Array(W * H);
for (let i = 0; i < W * H; i++) {
  const d = coast(i);
  if (wet[i]) relief[i] = surface[i]!;
  else if (d >= RELIEF_EASE_PX || waterShare[i]! < 1e-6) relief[i] = smooth[i]!;
  else {
    const near = waterLevels[i]! / waterShare[i]!;
    relief[i] = near + (smooth[i]! - near) * smoothstep(RELIEF_SHORE_PX, RELIEF_EASE_PX, d);
  }
}
const [RW, RH] = [W / RELIEF_CELL, H / RELIEF_CELL];
const reliefOut = new Int16Array(RW * RH);
for (let y = 0; y < RH; y++) {
  for (let x = 0; x < RW; x++) {
    let sum = 0;
    for (let j = 0; j < RELIEF_CELL; j++) for (let i = 0; i < RELIEF_CELL; i++) sum += relief[(RELIEF_CELL * y + j) * W + RELIEF_CELL * x + i]!;
    reliefOut[y * RW + x] = Math.round(sum / (RELIEF_CELL * RELIEF_CELL));
  }
}
// No slope steeper than RELIEF_STEEPEST: each cell at most that much higher than its neighbours allow (in metres a
// cell, its diagonal neighbours a cell and a half off as a chamfer's), sweeping down and back up the rows until
// nothing changes; peaks come down, valleys stay; the waters keep their level.
{
  const rise = (RELIEF_STEEPEST / RELIEF_SCALE) * (RELIEF_CELL / DETAIL);
  const water = new Uint8Array(RW * RH);
  for (let y = 0; y < RH; y++) {
    for (let x = 0; x < RW; x++) {
      let allWet = 1;
      for (let j = 0; j < RELIEF_CELL && allWet; j++) {
        for (let i = 0; i < RELIEF_CELL && allWet; i++) {
          if (!wet[(RELIEF_CELL * y + j) * W + RELIEF_CELL * x + i]) allWet = 0;
        }
      }
      water[y * RW + x] = allWet;
    }
  }
  const steps: [number, number, number][] = [
    [-1, 0, rise],
    [0, -1, rise],
    [-1, -1, rise * Math.SQRT2],
    [1, -1, rise * Math.SQRT2],
  ];
  for (let pass = 0; pass < 12; pass++) {
    let changed = 0;
    for (const way of [1, -1]) {
      for (let k = 0; k < RH; k++) {
        const y = way > 0 ? k : RH - 1 - k;
        for (let j = 0; j < RW; j++) {
          const x = way > 0 ? j : RW - 1 - j;
          const i = y * RW + x;
          if (water[i]) continue;
          let most = reliefOut[i]!;
          for (const [dx, dy, up] of steps) {
            const ny = y + dy * way;
            if (ny < 0 || ny >= RH) continue;
            const n = ny * RW + ((x + dx * way + RW) % RW);
            most = Math.min(most, reliefOut[n]! + up);
          }
          if (most < reliefOut[i]!) {
            reliefOut[i] = Math.floor(most);
            changed++;
          }
        }
      }
    }
    if (changed === 0) break;
  }
}
for (let y = 0; y < RH; y++) for (let x = RW - 1; x > 0; x--) reliefOut[y * RW + x] = reliefOut[y * RW + x]! - reliefOut[y * RW + x - 1]!;
time("relief smoothed", t0);
// RELIEF_ONLY=1: only the relief (and terrain.json), for trying its numbers without the minutes the rest takes.
const writeMade = () =>
  writeFileSync(
    join(OUT, "terrain.json"),
    JSON.stringify({ detail: DETAIL, reliefCell: RELIEF_CELL / DETAIL, reliefScale: RELIEF_SCALE }) + "\n",
  );
if (process.env.RELIEF_ONLY) {
  writeFileSync(join(OUT, "relief.i16.zst"), zstdCompressSync(Buffer.from(reliefOut.buffer), { params: { [constants.ZSTD_c_compressionLevel]: 19 } }));
  writeMade();
  process.exit(0);
}

// Rows as differences, which pack far smaller.
for (let y = 0; y < H; y++) for (let x = W - 1; x > 0; x--) height[y * W + x] = height[y * W + x]! - height[y * W + x - 1]!;
// The depth at a quarter size: the mean over each 4 x 4 block's sea.
const depth = new Uint8Array((W / 4) * (H / 4));
for (let y = 0; y < H / 4; y++) {
  for (let x = 0; x < W / 4; x++) {
    let [sum, n] = [0, 0];
    for (let j = 0; j < 4; j++) {
      for (let i = 0; i < 4; i++) {
        const k = (4 * y + j) * W + 4 * x + i;
        if (coast(k) <= 0 && lakeOf[k] === 0) [sum, n] = [sum + seaDepth[k]!, n + 1];
      }
    }
    depth[y * (W / 4) + x] = n ? Math.round(255 * Math.sqrt(Math.min(1, sum / n / MAX_DEPTH_M))) : 0;
  }
}

// --- Ground and cover --------------------------------------------------------------------------------------------

t0 = performance.now();
const lc = await coverGrid(join(RAW, "LC100_discrete_2019.tif"));
time("land cover reduced", t0);

t0 = performance.now();
const read = async (file: string, channels: number): Promise<Uint8Array> => {
  const { data, info } = await sharp(join(RAW, file), { limitInputPixels: false }).raw().toBuffer({ resolveWithObject: true });
  if (info.width !== SW || info.height !== SH || info.channels !== channels) throw new Error(`${file}: unexpected ${info.width}x${info.height}x${info.channels}`);
  return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
};
const source = await read("world.200407.3x21600x10800.png", 3);
// Water in the source is today's, not the map's: cells the land cover finds mostly under water, or (where it has no
// data) as dark and blue as the sea, count out of the mean: alpha 0, and their color with it. Built-up cells are
// masked from LC100 and inpainted from surrounding farmland before resampling.
const inpaintTag = new Uint8Array(SW * SH);
for (let i = 0; i < SW * SH; i++) {
  const [r, g, b] = [source[3 * i]!, source[3 * i + 1]!, source[3 * i + 2]!];
  const water = lc.water[i]!;
  const seaLike = b > r + 8 && r + g + b < 240;
  if (water === WATER_UNKNOWN ? seaLike : water > WATER_UNKNOWN) {
    inpaintTag[i] = INPAINT_SKIP;
  } else if (lc.urban[i]! >= URBAN_MASK) {
    inpaintTag[i] = INPAINT_FILL;
  } else {
    inpaintTag[i] = landSourceWeight(lc.trees[i]!, lc.crops[i]!, lc.bare[i]!);
  }
}
inpaintGrid(source, inpaintTag, SW, SH);
time("urban inpainted", t0);

t0 = performance.now();
const weighted = new Uint8Array(SW * SH * 4);
for (let i = 0; i < SW * SH; i++) {
  if (inpaintTag[i] === INPAINT_SKIP) continue;
  weighted.set(source.subarray(3 * i, 3 * i + 3), 4 * i);
  weighted[4 * i + 3] = 1;
}
const colorSum = resample(weighted, 4, SW, SH, W, H);
time("ground resampled", t0);

// Land colors spread over the water and over land the source left white, breadth first from good land pixels.
const ground = new Uint8Array(W * H * 3);
const done = new Uint8Array(W * H);
frontier = [];
for (let i = 0; i < W * H; i++) {
  const weight = colorSum[4 * i + 3]!;
  if (coast(i) <= 0 || weight < 0.5) continue;
  for (let c = 0; c < 3; c++) ground[3 * i + c] = Math.round(colorSum[4 * i + c]! / weight);
  done[i] = 1;
  frontier.push(i);
}
while (frontier.length > 0) {
  const next: number[] = [];
  for (const i of frontier) {
    const x = i % W;
    for (const j of [i - x + ((x + 1) % W), i - x + ((x + W - 1) % W), i - W, i + W]) {
      if (j < 0 || j >= W * H || done[j]) continue;
      done[j] = 1;
      ground.copyWithin(3 * j, 3 * i, 3 * i + 3);
      next.push(j);
    }
  }
  frontier = next;
}

const coverSource = new Uint8Array(SW * SH * 4);
for (let i = 0; i < SW * SH; i++) {
  coverSource[4 * i] = lc.trees[i]!;
  coverSource[4 * i + 1] = lc.conifers[i]!;
  coverSource[4 * i + 2] = lc.crops[i]!;
  coverSource[4 * i + 3] = 255 - lc.bare[i]!;
}
// A loop, not Uint8Array.from: that gathers its 2^27 values in an array first, past what V8 allows.
const coverMean = resample(coverSource, 4, SW, SH, W, H);
const coverOut = new Uint8Array(coverMean.length);
for (let i = 0; i < coverMean.length; i++) coverOut[i] = Math.round(coverMean[i]!);

// --- Output ------------------------------------------------------------------------------------------------------

mkdirSync(OUT, { recursive: true });
const heightPacked = zstdCompressSync(Buffer.from(height.buffer), { params: { [constants.ZSTD_c_compressionLevel]: 19 } });
writeFileSync(join(OUT, "height.i16.zst"), heightPacked);
const reliefPacked = zstdCompressSync(Buffer.from(reliefOut.buffer), { params: { [constants.ZSTD_c_compressionLevel]: 19 } });
writeFileSync(join(OUT, "relief.i16.zst"), reliefPacked);
const depthFile = await sharp(depth, { raw: { width: W / 4, height: H / 4, channels: 1 } }).webp({ quality: 90 }).toBuffer();
writeFileSync(join(OUT, "depth.webp"), depthFile);
// WebP holds at most 16,383 pixels a side: a finer terrain's colors a pixel or two narrower (they are read by place).
const webpWide = Math.min(W, 16382);
const groundFile = await sharp(ground, { raw: { width: W, height: H, channels: 3 } }).resize(webpWide, H, { fit: "fill" }).webp({ quality: 85 }).toBuffer();
writeFileSync(join(OUT, "ground.webp"), groundFile);
const coverFile = await sharp(coverOut, { raw: { width: W, height: H, channels: 4 } }).resize(webpWide, H, { fit: "fill" }).webp({ quality: 85, alphaQuality: 90, exact: true }).toBuffer();
writeFileSync(join(OUT, "cover.webp"), coverFile);
writeFileSync(join(OUT, "lakes.json"), JSON.stringify({ surfaceMetres: lakeLevels.slice(1) }) + "\n");
writeMade();

const mb = (n: number) => (n / 1e6).toFixed(1);
console.log(
  `godot/data/terrain: height ${mb(heightPacked.length)} MB, depth ${mb(depthFile.length)} MB, ground ${mb(groundFile.length)} MB, cover ${mb(coverFile.length)} MB, lake class ${(classPacked.length / 1024).toFixed(0)} KB; ` +
    `${lakeCount} lakes (Victoria ${lakeLevels[3]} m, Titicaca ${lakeLevels[20]} m)`,
);
