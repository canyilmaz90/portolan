// Land cover for the terrain's cover layer (scripts/map/terrain.ts): the Copernicus Global Land Service's 2019 land
// cover map (LC100: 100 m, discrete classes, CC BY 4.0) reduced to the terrain grid of a minute of arc. Per cell:
// the share of its land under trees (open forest counting half), the share under crops, the share of the trees
// that are conifers (mixed or unknown forest counting half), the share of bare or sparsely grown land, the share
// built up (class 50), and the share of the whole cell under water (sea, lakes, reservoirs; WATER_UNKNOWN where the
// map has no data). It's today's land, not 1000 AD's: Europe and China were more wooded then. The map holds about
// 50 billion pixels, so worker threads each reduce a band of rows.

import { availableParallelism } from "node:os";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";
import { fromFile } from "geotiff";

/** The terrain grid: a minute of arc a cell. */
const [W, H] = [21600, 10800];
const CELLS_PER_DEGREE = 60;
/** Output rows reduced per read: a band of input rows about half a degree tall. */
const BAND_ROWS = 30;

export interface CoverGrid {
  /** Shares from 0 to 255, row by row from the north-west. */
  trees: Uint8Array<ArrayBuffer>;
  crops: Uint8Array<ArrayBuffer>;
  conifers: Uint8Array<ArrayBuffer>;
  bare: Uint8Array<ArrayBuffer>;
  water: Uint8Array<ArrayBuffer>;
  urban: Uint8Array<ArrayBuffer>;
}

/** The water share of a cell the map holds no data for. */
export const WATER_UNKNOWN = 128;
const KEYS = ["trees", "crops", "conifers", "bare", "water", "urban"] as const;
const grid = (n: number): CoverGrid => ({
  trees: new Uint8Array(n),
  crops: new Uint8Array(n),
  conifers: new Uint8Array(n),
  bare: new Uint8Array(n),
  water: new Uint8Array(n).fill(WATER_UNKNOWN),
  urban: new Uint8Array(n),
});

interface Job {
  file: string;
  rows: [number, number];
}

/** Reduce the LC100 map at `file` to the terrain grid. */
export async function coverGrid(file: string): Promise<CoverGrid> {
  const out = grid(W * H);
  const workers = Math.max(1, Math.min(16, availableParallelism() - 2));
  const per = Math.ceil(H / BAND_ROWS / workers) * BAND_ROWS;
  await Promise.all(
    Array.from({ length: workers }, (_, i) => {
      const rows: [number, number] = [i * per, Math.min(H, (i + 1) * per)];
      if (rows[0] >= rows[1]) return Promise.resolve();
      return new Promise<void>((resolve, reject) => {
        const worker = new Worker(new URL(import.meta.url), { workerData: { file, rows } satisfies Job });
        worker.on("message", (part: CoverGrid) => {
          for (const key of KEYS) out[key].set(part[key], rows[0] * W);
          resolve();
        });
        worker.on("error", reject);
      });
    }),
  );
  return out;
}

/**
 * LC100 classes: 40 cropland, 50 built-up, 60 bare or sparse vegetation, 80 permanent water; 111-116 closed forest
 * and 121-126 open forest, by leaf type; 0 no data, 200 open sea. Today's cities stand mostly on what was farmland in
 * 1000 AD, so built-up land counts as crops.
 */
function classWeights(): { tree: Uint8Array; conifer: Uint8Array; crop: Uint8Array } {
  const [tree, conifer, crop] = [new Uint8Array(256), new Uint8Array(256), new Uint8Array(256)];
  crop[40] = 1;
  crop[50] = 1;
  // Twice the share, so open forest's half stays whole: closed 2, open 1; conifers (of that) needleleaf all,
  // mixed and unknown half.
  for (const [base, weight] of [
    [110, 2],
    [120, 1],
  ] as const) {
    for (const leaf of [1, 2, 3, 4, 5, 6]) {
      tree[base + leaf] = weight;
      conifer[base + leaf] = leaf === 1 || leaf === 3 ? 2 * weight : leaf === 5 || leaf === 6 ? weight : 0;
    }
  }
  return { tree, conifer, crop };
}

async function reduce({ file, rows: [r0, r1] }: Job): Promise<CoverGrid> {
  const image = await (await fromFile(file)).getImage();
  const [west, , , north] = image.getBoundingBox();
  const [width, height] = [image.getWidth(), image.getHeight()];
  const [px, py] = image.getResolution().map(Math.abs) as [number, number];
  // The output column of each input column.
  const column = new Int32Array(width);
  for (let x = 0; x < width; x++) column[x] = Math.min(W - 1, Math.max(0, Math.floor((west! + (x + 0.5) * px + 180) * CELLS_PER_DEGREE)));
  const { tree, conifer, crop } = classWeights();
  const out = grid((r1 - r0) * W);
  const counts = () => new Uint32Array(BAND_ROWS * W);
  const [land, trees, conifers, crops, bare, seen, water, urban] = [counts(), counts(), counts(), counts(), counts(), counts(), counts(), counts()];
  for (let band = r0; band < r1; band += BAND_ROWS) {
    const rows = Math.min(BAND_ROWS, r1 - band);
    // Input rows whose centers lie in the band's latitudes.
    const top = 90 - band / CELLS_PER_DEGREE;
    const bottom = 90 - (band + rows) / CELLS_PER_DEGREE;
    const y0 = Math.max(0, Math.ceil((north! - top) / py - 0.5));
    const y1 = Math.min(height, Math.ceil((north! - bottom) / py - 0.5));
    if (y0 >= y1) continue;
    for (const a of [land, trees, conifers, crops, bare, seen, water, urban]) a.fill(0);
    const [data] = (await image.readRasters({ window: [0, y0, width, y1], samples: [0] })) as unknown as [Uint8Array];
    for (let y = y0; y < y1; y++) {
      const row = Math.min(rows - 1, Math.max(0, Math.floor((90 - (north! - (y + 0.5) * py)) * CELLS_PER_DEGREE) - band));
      const at = (y - y0) * width;
      for (let x = 0; x < width; x++) {
        const v = data[at + x]!;
        if (v === 0) continue;
        const o = row * W + column[x]!;
        seen[o]!++;
        if (v === 80 || v === 200) water[o]!++;
        if (v === 200) continue;
        land[o]!++;
        if (v === 50) urban[o]!++;
        if (v === 60) bare[o]!++;
        trees[o]! += tree[v]!;
        conifers[o]! += conifer[v]!;
        crops[o]! += crop[v]!;
      }
    }
    for (let i = 0; i < rows * W; i++) {
      const o = (band - r0) * W + i;
      if (seen[i]) out.water[o] = Math.round((255 * water[i]!) / seen[i]!);
      if (!land[i]) continue;
      out.bare[o] = Math.round((255 * bare[i]!) / land[i]!);
      out.trees[o] = Math.round((255 * trees[i]!) / (2 * land[i]!));
      out.crops[o] = Math.round((255 * crops[i]!) / land[i]!);
      out.urban[o] = Math.round((255 * urban[i]!) / land[i]!);
      out.conifers[o] = trees[i] ? Math.round((255 * conifers[i]!) / (2 * trees[i]!)) : 0;
    }
  }
  return out;
}

if (!isMainThread) {
  const part = await reduce(workerData as Job);
  parentPort!.postMessage(
    part,
    KEYS.map((key) => part[key].buffer),
  );
}
