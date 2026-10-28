// Build the terrain tile pyramid (layout in scripts/map/terrain.ts) from the rasters in data/raw/terrain:
//   color   Natural Earth II, land cover with shaded relief (NE2_HR_LC_SR): the terrain map
//   relief  Natural Earth's grey shaded relief (SR_HR): under the political map's colors
//   height  NOAA ETOPO 2022 60" surface elevation: the 3D close-up
//   cover   Copernicus land cover (LC100, 2019) reduced by cover.ts: forests, conifers and fields in the 3D close-up
//   depth   ETOPO's depths below sea level: the terrain map's sea
// The first three are 21600 x 10800 lon/lat grids of the same cells, public domain; cover is reduced to that grid. The sources paint the sea white or
// flat grey; the map draws its own sea over it, but its coastline and the rasters' differ by up to a pixel, so land
// colors are spread a few pixels out to sea first, and no sea color shows along the vector coast. Tiles with no
// land are left out from level 1 on, and depth tiles with no sea.
// Usage: npm run terrain:download && npm run terrain:build

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fromFile } from "geotiff";
import sharp from "sharp";
import { COVER_LAND, encodeDepth, encodeHeight, LAYER_LEVELS, TERRAIN_LAYERS, TERRAIN_LEVELS, type TerrainIndex, type TerrainLayer, TILE_PX, tileGrid } from "../map/terrain.ts";
import { ROOT } from "../map/paths.ts";
import { coverGrid } from "./cover.ts";

const RAW = join(ROOT, "data/raw/terrain");
const OUT = join(ROOT, "build/terrain");
const [W, H] = [21600, 10800];
/** How far (pixels) land colors spread out to sea. */
const SPREAD_PX = 6;
/**
 * WebP quality. Cover's channels are data, not color, and lossy WebP blends them a little (it halves color
 * detail): blurred by about a pixel first, they come back within about 1 of 255, at a tenth of near-lossless's size.
 */
const QUALITY: Record<TerrainLayer, number> = { color: 80, relief: 75, height: 90, cover: 75, depth: 80 };

interface Level {
  w: number;
  h: number;
  color: Uint8Array;
  relief: Uint8Array;
  /** Metres, sea and below sea level as 0. */
  height: Float32Array;
  /** Metres below sea level (the sea's and the few depressions on land), above it 0. */
  depth: Float32Array;
  /** RGB: trees, crops, land flag and conifers (see COVER_LAND). */
  cover: Uint8Array;
  land: Uint8Array;
}

console.log("reading rasters");
const read = async (file: string, channels: number) => {
  const image = sharp(join(RAW, file), { limitInputPixels: false });
  // sharp hands greyscale back as RGB unless told to keep one channel.
  const { data, info } = await (channels === 1 ? image.extractChannel(0) : image).raw().toBuffer({ resolveWithObject: true });
  if (info.width !== W || info.height !== H || info.channels !== channels) throw new Error(`${file}: expected ${W}x${H}x${channels}, got ${info.width}x${info.height}x${info.channels}`);
  return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
};
const color = await read("NE2_HR_LC_SR/NE2_HR_LC_SR.tif", 3);
const relief = await read("SR_HR/SR_HR.tif", 1);
const etopo = await (await fromFile(join(RAW, "ETOPO_2022_v1_60s_N90W180_surface.tif"))).getImage();
if (etopo.getWidth() !== W || etopo.getHeight() !== H) throw new Error(`ETOPO: expected ${W}x${H}, got ${etopo.getWidth()}x${etopo.getHeight()}`);
const elevation = (await etopo.readRasters({ interleave: true })) as unknown as ArrayLike<number>;

console.log("finding land and spreading its colors out to sea");
const land = new Uint8Array(W * H);
const height = new Float32Array(W * H);
const depth = new Float32Array(W * H);
for (let i = 0; i < W * H; i++) {
  const e = elevation[i]!;
  height[i] = Math.max(0, e);
  // The sources' sea is white (color) and below sea level (ETOPO); a depression on land keeps its land color.
  const white = color[3 * i]! >= 245 && color[3 * i + 1]! >= 245 && color[3 * i + 2]! >= 245;
  land[i] = e > 0 || !white ? 1 : 0;
  // Depth by ETOPO alone: the colors' sea isn't white along every coast.
  depth[i] = Math.max(0, -e);
}
spread();

console.log("reducing land cover (a few minutes)");
const lc = await coverGrid(join(RAW, "LC100_discrete_2019.tif"));
const cover = new Uint8Array(W * H * 3);
for (let i = 0; i < W * H; i++) {
  if (!land[i]) continue;
  cover[3 * i] = lc.trees[i]!;
  cover[3 * i + 1] = lc.crops[i]!;
  cover[3 * i + 2] = COVER_LAND + Math.round((lc.conifers[i]! * (255 - COVER_LAND)) / 255);
}

const levels: Level[] = [{ w: W, h: H, color, relief, height, depth, cover, land }];
while (levels.length < TERRAIN_LEVELS) levels.unshift(halve(levels[0]!));
blur(levels[LAYER_LEVELS.cover - 1]!);

rmSync(OUT, { recursive: true, force: true });
const index: TerrainIndex = { tilePx: TILE_PX, layers: { color: [], relief: [], height: [], cover: [], depth: [] } };
let bytes = 0;
for (const [z, level] of levels.entries()) {
  const { cols, rows } = tileGrid(z);
  if (level.w !== cols * TILE_PX || level.h !== rows * TILE_PX) throw new Error(`level ${z}: ${level.w}x${level.h} doesn't make ${cols}x${rows} tiles`);
  for (const layer of TERRAIN_LAYERS) index.layers[layer][z] = [];
  for (let ty = 0; ty < rows; ty++) {
    for (let tx = 0; tx < cols; tx++) {
      const { land, sea } = holds(level, tx, ty);
      for (const layer of TERRAIN_LAYERS) {
        if (z >= LAYER_LEVELS[layer] || (z > 0 && !(layer === "depth" ? sea : land))) continue;
        const file = join(OUT, layer, String(z), `${tx}-${ty}.webp`);
        mkdirSync(join(OUT, layer, String(z)), { recursive: true });
        const data = await encode(level, layer, tx, ty);
        writeFileSync(file, data);
        bytes += data.length;
        index.layers[layer][z]!.push(`${tx}-${ty}`);
      }
    }
  }
  console.log(`level ${z}: ${index.layers.color[z]!.length} tiles, ${(bytes / 1e6).toFixed(1)} MB so far`);
}
writeFileSync(join(OUT, "index.json"), JSON.stringify(index) + "\n");
console.log(`wrote build/terrain: ${(bytes / 1e6).toFixed(1)} MB`);

/** Sea pixels within SPREAD_PX of land take the color and relief of the land pixel nearest them (breadth first). */
function spread(): void {
  const done = new Uint8Array(land);
  let frontier: number[] = [];
  for (let y = 1; y < H - 1; y++) {
    for (let x = 1; x < W - 1; x++) {
      const i = y * W + x;
      if (land[i] && (!land[i - 1] || !land[i + 1] || !land[i - W] || !land[i + W])) frontier.push(i);
    }
  }
  for (let step = 0; step < SPREAD_PX; step++) {
    const next: number[] = [];
    for (const i of frontier) {
      for (const j of [i - 1, i + 1, i - W, i + W]) {
        if (j < 0 || j >= W * H || done[j]) continue;
        done[j] = 1;
        color[3 * j] = color[3 * i]!;
        color[3 * j + 1] = color[3 * i + 1]!;
        color[3 * j + 2] = color[3 * i + 2]!;
        relief[j] = relief[i]!;
        next.push(j);
      }
    }
    frontier = next;
  }
}

/** The next coarser level: each pixel the mean of four (land: any of them). */
function halve(l: Level): Level {
  const [w, h] = [l.w / 2, l.h / 2];
  const out: Level = {
    w,
    h,
    color: new Uint8Array(w * h * 3),
    relief: new Uint8Array(w * h),
    height: new Float32Array(w * h),
    depth: new Float32Array(w * h),
    cover: new Uint8Array(w * h * 3),
    land: new Uint8Array(w * h),
  };
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const o = y * w + x;
      const [a, b, c, d] = [2 * y * l.w + 2 * x, 2 * y * l.w + 2 * x + 1, (2 * y + 1) * l.w + 2 * x, (2 * y + 1) * l.w + 2 * x + 1];
      for (let k = 0; k < 3; k++) {
        out.color[3 * o + k] = (l.color[3 * a + k]! + l.color[3 * b + k]! + l.color[3 * c + k]! + l.color[3 * d + k]! + 2) >> 2;
        out.cover[3 * o + k] = (l.cover[3 * a + k]! + l.cover[3 * b + k]! + l.cover[3 * c + k]! + l.cover[3 * d + k]! + 2) >> 2;
      }
      out.relief[o] = (l.relief[a]! + l.relief[b]! + l.relief[c]! + l.relief[d]! + 2) >> 2;
      out.height[o] = (l.height[a]! + l.height[b]! + l.height[c]! + l.height[d]!) / 4;
      out.depth[o] = (l.depth[a]! + l.depth[b]! + l.depth[c]! + l.depth[d]!) / 4;
      out.land[o] = l.land[a]! | l.land[b]! | l.land[c]! | l.land[d]!;
    }
  }
  return out;
}

/** Smooths a level's cover (a [1, 2, 1] / 4 pass across, then down, per channel; about a pixel's blur). */
function blur(l: Level): void {
  const tmp = new Uint8Array(l.cover.length);
  const pass = (from: Uint8Array, to: Uint8Array, size: number, index: (a: number, b: number) => number, lines: number) => {
    for (let a = 0; a < lines; a++) {
      for (let b = 0; b < size; b++) {
        const [i, prev, next] = [index(a, b), index(a, Math.max(0, b - 1)), index(a, Math.min(size - 1, b + 1))];
        for (let k = 0; k < 3; k++) to[3 * i + k] = (from[3 * prev + k]! + 2 * from[3 * i + k]! + from[3 * next + k]! + 2) >> 2;
      }
    }
  };
  pass(l.cover, tmp, l.w, (y, x) => y * l.w + x, l.h);
  pass(tmp, l.cover, l.h, (x, y) => y * l.w + x, l.w);
}

/** Whether a tile holds any land, and any sea floor. */
function holds(l: Level, tx: number, ty: number): { land: boolean; sea: boolean } {
  let [land, sea] = [false, false];
  for (let y = ty * TILE_PX; y < (ty + 1) * TILE_PX && !(land && sea); y++) {
    for (let x = tx * TILE_PX; x < (tx + 1) * TILE_PX; x++) {
      const i = y * l.w + x;
      if (l.land[i]) land = true;
      if (l.depth[i]! > 0) sea = true;
    }
  }
  return { land, sea };
}

async function encode(l: Level, layer: TerrainLayer, tx: number, ty: number): Promise<Buffer> {
  const channels = layer === "color" || layer === "cover" ? 3 : 1;
  const metres = layer === "depth" ? l.depth : l.height;
  const encodeMetres = layer === "depth" ? encodeDepth : encodeHeight;
  const tile = new Uint8Array(TILE_PX * TILE_PX * channels);
  for (let y = 0; y < TILE_PX; y++) {
    const row = (ty * TILE_PX + y) * l.w + tx * TILE_PX;
    if (layer === "color" || layer === "cover") tile.set(l[layer].subarray(3 * row, 3 * (row + TILE_PX)), 3 * y * TILE_PX);
    else if (layer === "relief") tile.set(l.relief.subarray(row, row + TILE_PX), y * TILE_PX);
    else for (let x = 0; x < TILE_PX; x++) tile[y * TILE_PX + x] = encodeMetres(metres[row + x]!);
  }
  const image = sharp(tile, { raw: { width: TILE_PX, height: TILE_PX, channels } });
  return image.webp({ quality: QUALITY[layer] }).toBuffer();
}
