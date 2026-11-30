import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { writeArrayBuffer } from "geotiff";
import {
  ANTHROME_FOREST,
  AREAS,
  areaMean,
  atlanticWeight,
  blur,
  coniferKeep,
  cover1490,
  distanceToSea,
  forestPatternCheck,
  HYDE_BAND_1500,
  inverseMiller,
  latitudeWeight,
  mediterraneanSea,
  miller,
  placeByScore,
  projectX,
  projectY,
  rasterizeAnthrome1500,
  rasterizeForestRings,
  rasterizeMarshes,
  readHyde1500,
  readWoodyMask,
  resampleFieldToCover,
  resampleHydeToCover,
  shares,
  slopeField,
  terrainGrade,
  treeKeep,
  unprojectLat,
  unprojectLon,
} from "./hyde.ts";

/** Writes a tiny float32 multi-band GeoTIFF for `readHyde1500`. */
async function writeHydeTif(file: string, w: number, h: number, bands: Float32Array[]): Promise<void> {
  const flat = new Float32Array(w * h * bands.length);
  for (let i = 0; i < w * h; i++) for (let b = 0; b < bands.length; b++) flat[i * bands.length + b] = bands[b]![i]!;
  writeFileSync(file, Buffer.from(await writeArrayBuffer(flat, { width: w, height: h })));
}

/** Writes a minimal polygon .shp Buffer from rings (each a [lon, lat][]). */
function makeShp(rings: [number, number][][]): Buffer {
  const records = rings.map((ring) => {
    const numPoints = ring.length;
    const content = Buffer.alloc(44 + 4 + numPoints * 16);
    content.writeInt32LE(5, 0); // polygon
    const xs = ring.map((p) => p[0]);
    const ys = ring.map((p) => p[1]);
    content.writeDoubleLE(Math.min(...xs), 4);
    content.writeDoubleLE(Math.min(...ys), 12);
    content.writeDoubleLE(Math.max(...xs), 20);
    content.writeDoubleLE(Math.max(...ys), 28);
    content.writeInt32LE(1, 36); // numParts
    content.writeInt32LE(numPoints, 40);
    content.writeInt32LE(0, 44); // parts[0]
    for (let i = 0; i < numPoints; i++) {
      content.writeDoubleLE(ring[i]![0], 48 + i * 16);
      content.writeDoubleLE(ring[i]![1], 48 + i * 16 + 8);
    }
    const rec = Buffer.alloc(8);
    rec.writeInt32BE(1, 0); // record number
    rec.writeInt32BE(content.length / 2, 4); // content length in 16-bit words
    return Buffer.concat([rec, content]);
  });
  const totalWords = records.reduce((a, rec) => a + rec.length / 2, 0);
  const header = Buffer.alloc(100);
  header.writeInt32BE(9994, 0);
  header.writeInt32BE(50 + totalWords, 24); // file length in 16-bit words
  header.writeInt32LE(1000, 28);
  header.writeInt32LE(5, 32);
  return Buffer.concat([header, ...records]);
}

/** A baseline CSV with id + 75 time steps, the AD 1500 column (index 26, the 26th time step) set per row. */
function makeCsv(rows: [number, number][]): string {
  const header = "id," + Array.from({ length: 75 }, (_, i) => (i === 25 ? "1500AD" : `c${i}`)).join(",");
  const lines = rows.map(([id, cls]) => {
    const cols = Array.from({ length: 75 }, () => "0");
    cols[25] = String(cls); // time step 25 (0-based) = AD 1500, column index 26 with the id
    return `${id},${cols.join(",")}`;
  });
  return [header, ...lines].join("\n");
}

describe("terrain 1490 cover (P-40)", () => {
  it("projects and unprojects lon/lat through the Miller grid", () => {
    const [W, H, latTop] = [16384, 8192, 85];
    for (const [lon, lat] of [
      [9, 44],
      [12, 41.8],
      [0, 0],
      [-70, 45],
    ] as [number, number][]) {
      const x = projectX(lon, W);
      const y = projectY(lat, W, H, latTop);
      expect(unprojectLon(x, W)).toBeCloseTo(lon, 5);
      expect(unprojectLat(y, W, H, latTop)).toBeCloseTo(lat, 4);
    }
  });

  it("miller and its inverse agree", () => {
    for (const lat of [30, 40, 44, 47, -10, 80]) {
      expect(inverseMiller(miller(lat))).toBeCloseTo(lat, 6);
    }
  });

  it("treeKeep clears the low slopes and keeps the beech belt", () => {
    expect(treeKeep(0, 0.1)).toBeLessThan(0.5);
    expect(treeKeep(500, 0.1)).toBeLessThan(0.5);
    expect(treeKeep(1600, 0.1)).toBeGreaterThan(0.9);
    // Steeper ground keeps a little more (pasture and thin wood, not re-ploughed).
    expect(treeKeep(400, 0.5)).toBeLessThan(treeKeep(400, 0.05));
  });

  it("coniferKeep cuts the lowland plantations and keeps the upper fir", () => {
    expect(coniferKeep(200)).toBeLessThan(0.35);
    expect(coniferKeep(2500)).toBeGreaterThan(0.95);
    expect(coniferKeep(1400)).toBeGreaterThan(coniferKeep(200));
  });

  it("slopeField measures a steady ramp and returns flat for flat ground", () => {
    const [W, H] = [32, 16];
    const ramp = new Float32Array(W * H);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) ramp[y * W + x] = 100 * x;
    const s = slopeField(ramp, W, H);
    // Away from the top/bottom rows the slope is ~100 m / cell.
    const mid = s[5 * W + 16]!;
    expect(mid).toBeGreaterThan(0.04);
    const flat = slopeField(new Float32Array(W * H), W, H);
    expect(flat[5 * W + 16]).toBe(0);
  });

  it("rasterizeMarshes fills a ring and leaves the outside clear", () => {
    const [W, H, latTop] = [4096, 2048, 85];
    const ring: [number, number][] = [
      [11.7, 41.0],
      [12.5, 41.0],
      [12.5, 41.8],
      [11.7, 41.8],
    ];
    const mask = rasterizeMarshes([{ name: "t", kind: "marsh", source: "t", ring }], W, H, latTop);
    const inside = (lon: number, lat: number) => mask[Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(lon, W))]!;
    expect(inside(12.1, 41.4)).toBeGreaterThan(0.9);
    expect(inside(12.1, 42.3)).toBe(0);
  });

  it("cover1490 clears crops and trees inside a marsh and not outside it", () => {
    const [W, H, latTop] = [4096, 2048, 85];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 200; // trees
      cover[4 * i + 1] = 100; // conifers
      cover[4 * i + 2] = 180; // crops
      cover[4 * i + 3] = 250; // not bare
    }
    const heights = new Float32Array(W * H).fill(50);
    const land = new Float32Array(W * H).fill(1);
    const ring: [number, number][] = [
      [11.9, 41.2],
      [12.3, 41.2],
      [12.3, 41.5],
      [11.9, 41.5],
    ];
    const out = cover1490(cover, heights, land, W, H, latTop, [{ name: "t", kind: "marsh", source: "t", ring }]);
    const i = (lon: number, lat: number) => Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(lon, W));
    const inMarsh = i(12.1, 41.3);
    expect(out[4 * inMarsh + 2]).toBeLessThan(40); // crops gone
    expect(out[4 * inMarsh]).toBeLessThan(40); // trees gone
    const outside = i(12.1, 42.3);
    expect(out[4 * outside + 2]).toBe(180);
  });

  it("cover1490 cuts the reforestation on the Mediterranean coast and leaves the far world alone", () => {
    const [W, H, latTop] = [16384, 8192, 85];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 255;
      cover[4 * i + 1] = 255;
      cover[4 * i + 2] = 0;
      cover[4 * i + 3] = 255;
    }
    const heights = new Float32Array(W * H).fill(400); // below the beech belt
    // Land everywhere, sea over the Mediterranean basin (lon -6..28, lat 35.5..44): the seeds sit in it, and the
    // Ligurian coast at 44.3 N is land just north of its shore.
    const land = new Float32Array(W * H).fill(1);
    const sx0 = Math.floor(projectX(-6, W));
    const sx1 = Math.ceil(projectX(28, W));
    const sy0 = Math.floor(projectY(44, W, H, latTop));
    const sy1 = Math.ceil(projectY(35.5, W, H, latTop));
    for (let y = sy0; y <= sy1; y++) for (let x = sx0; x <= sx1; x++) land[y * W + x] = -1;
    const out = cover1490(cover, heights, land, W, H, latTop, []);
    const idx = (lon: number, lat: number) => Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(lon, W));
    expect(out[4 * idx(9, 44.3)]).toBeLessThan(255); // Ligurian coast: reforestation cut
    expect(out[4 * idx(10, 25)]).toBe(255); // Sahara: outside the belt, untouched
    expect(out[4 * idx(-9, 40)]).toBe(255); // Atlantic Iberia: off the Mediterranean, untouched
  });

  it("mediterraneanSea floods the connected sea and distanceToSea grows smoothly", () => {
    const [W, H, latTop] = [512, 256, 85];
    const land = new Float32Array(W * H).fill(1);
    // A sea rectangle lon -6..20, lat 37..43, holding the seeds; land elsewhere.
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const lon = unprojectLon(x, W);
        const lat = unprojectLat(y, W, H, latTop);
        if (lon >= -6 && lon <= 20 && lat >= 37 && lat <= 43) land[y * W + x] = -1;
      }
    }
    const sea = mediterraneanSea(land, W, H, latTop);
    const at = (lon: number, lat: number) => sea.mask[(Math.round(projectY(lat, W, H, latTop)) - sea.y0) * sea.w + Math.round(projectX(lon, W)) - sea.x0]!;
    expect(at(10, 40)).toBe(1); // deep in the flood
    expect(at(10, 35)).toBe(0); // south, land outside the box's sea
    expect(at(10, 45)).toBe(0); // north, land
    const d = distanceToSea(sea);
    const dl = (lon: number, lat: number) => d[(Math.round(projectY(lat, W, H, latTop)) - sea.y0) * sea.w + Math.round(projectX(lon, W)) - sea.x0]!;
    expect(dl(10, 40)).toBe(0); // in the sea
    expect(dl(10, 44)).toBeGreaterThan(dl(10, 43.5)!); // farther inland, farther from the sea
  });

  it("latitudeWeight and atlanticWeight fade with wide soft bands", () => {
    expect(latitudeWeight(40)).toBeCloseTo(1, 5);
    expect(latitudeWeight(60)).toBe(0);
    expect(latitudeWeight(20)).toBe(0);
    expect(latitudeWeight(34)).toBeGreaterThan(0);
    expect(latitudeWeight(34)).toBeLessThan(1);
    expect(atlanticWeight(-9)).toBe(0);
    expect(atlanticWeight(0)).toBe(1);
  });

  it("distanceToSea returns 0 at the sea and grows away", () => {
    // A 4 x 4 grid with a single sea cell at (0, 0).
    const sea = { mask: Uint8Array.from([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), x0: 0, y0: 0, w: 4, h: 4 };
    const d = distanceToSea(sea);
    expect(d[0]).toBe(0);
    expect(d[1]).toBeCloseTo(1, 1); // one step right
    expect(d[4]).toBeCloseTo(1, 1); // one step down
    expect(d[15]).toBeCloseTo(4, 0); // the far corner, three diagonal steps
  });

  it("readHyde1500 reads a band as fractions 0..1 with the ocean NaN as 0", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hyde-"));
    const cropFile = join(dir, "cropland.tif");
    const grazeFile = join(dir, "grazing.tif");
    const [w, h] = [4, 3];
    const zero = new Float32Array(w * h);
    const cropBand = Float32Array.from([50, 0, NaN, 100, 0, 25, NaN, 50, 75, 0, 0, 0]);
    const grazeBand = Float32Array.from([10, 20, NaN, 30, 0, 5, NaN, 0, 0, 0, 0, 0]);
    await writeHydeTif(cropFile, w, h, [zero, cropBand]);
    await writeHydeTif(grazeFile, w, h, [zero, grazeBand]);
    const hyde = await readHyde1500(cropFile, grazeFile, 1);
    expect(hyde.w).toBe(w);
    expect(hyde.h).toBe(h);
    expect(hyde.crop[0]).toBeCloseTo(0.5);
    expect(hyde.crop[2]).toBe(0); // ocean NaN -> 0
    expect(hyde.crop[3]).toBeCloseTo(1);
    expect(hyde.graze[2]).toBe(0);
    expect(hyde.graze[0]).toBeCloseTo(0.1);
    expect(HYDE_BAND_1500).toBe(25); // AD 1500's band in HYDE 3.2's time steps
  });

  it("blur smooths an impulse and preserves the total", () => {
    const [W, H] = [64, 64];
    const src = new Float32Array(W * H);
    src[32 * W + 32] = 1;
    const out = blur(src, W, H, 2);
    expect(out.reduce((a, b) => a + b, 0)).toBeCloseTo(1, 3);
    expect(out[32 * W + 32]).toBeLessThan(1);
    expect(out[32 * W + 34]).toBeGreaterThan(0);
  });

  it("placeByScore fills the target share, on a uniform score too", () => {
    const [W, H] = [96, 96];
    const avail = new Float32Array(W * H).fill(1);
    const score = new Float32Array(W * H).fill(0.4); // a plateau: every pixel ties
    const target = new Float32Array(W * H).fill(0.25);
    const out = placeByScore(target, score, new Float32Array(W * H), avail, avail, W, H, 8);
    const mean = out.reduce((a, b) => a + b, 0) / (W * H);
    expect(mean).toBeCloseTo(0.25, 2);
  });

  it("placeByScore keeps the higher score and respects the available land", () => {
    const [W, H] = [128, 128];
    const avail = new Float32Array(W * H);
    const score = new Float32Array(W * H);
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const i = y * W + x;
        avail[i] = x < 100 ? 1 : 0; // the last columns are not available (sea)
        score[i] = x / W; // a west-east gradient
      }
    }
    const target = new Float32Array(W * H).fill(0.3);
    const out = placeByScore(target, score, new Float32Array(W * H), avail, avail, W, H, 10);
    const colMean = (x0: number, x1: number): number => {
      let [s, n] = [0, 0];
      for (let y = 0; y < H; y++) for (let x = x0; x < x1; x++) { s += out[y * W + x]!; n++; }
      return s / n;
    };
    // The east (high score) gains more, the west (low score) less.
    expect(colMean(70, 100)).toBeGreaterThan(colMean(0, 30));
    expect(colMean(70, 100)).toBeGreaterThan(0.25);
    // Over the whole map the placed cover is about the target share.
    let sum = 0;
    for (let y = 0; y < H; y++) for (let x = 0; x < 100; x++) sum += out[y * W + x]!;
    const meanOverAvailable = sum / (H * 100);
    expect(meanOverAvailable).toBeGreaterThan(0.15);
    expect(meanOverAvailable).toBeLessThan(0.45);
    // Available land is never exceeded, and unavailable land stays empty.
    for (let i = 0; i < W * H; i++) {
      expect(out[i]!).toBeLessThanOrEqual(avail[i]! + 1e-6);
      if (avail[i] === 0) expect(out[i]).toBe(0);
    }
  });

  it("placeByScore leaves a soft edge, not a step", () => {
    const [W, H] = [128, 64];
    const avail = new Float32Array(W * H).fill(1);
    const score = new Float32Array(W * H);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) score[y * W + x] = x / W;
    const target = new Float32Array(W * H).fill(0.5);
    const out = placeByScore(target, score, new Float32Array(W * H), avail, avail, W, H, 10);
    let partial = 0;
    for (const v of out) if (v > 0.05 && v < 0.95) partial++;
    expect(partial).toBeGreaterThan(0); // some pixels are partly wooded, not only 0 or 1
  });

  it("placeByScore removes cover from the worse ground first", () => {
    const [W, H] = [128, 64];
    const avail = new Float32Array(W * H).fill(1);
    const base = new Float32Array(W * H).fill(0.8);
    const score = new Float32Array(W * H);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) score[y * W + x] = x / W;
    const target = new Float32Array(W * H).fill(0.3);
    const out = placeByScore(target, score, base, avail, avail, W, H, 10);
    const colMean = (x0: number, x1: number): number => {
      let [s, n] = [0, 0];
      for (let y = 0; y < H; y++) for (let x = x0; x < x1; x++) { s += out[y * W + x]!; n++; }
      return s / n;
    };
    // The local mean follows the target, and the low score (west) loses more than the high score (east).
    expect(colMean(0, W)).toBeCloseTo(0.3, 1);
    expect(colMean(0, 30)).toBeLessThan(colMean(70, 100));
  });

  it("terrainGrade uses the real pixel spacing, which narrows with latitude", () => {
    const [W, H, latTop] = [360, 180, 85];
    const ramp = new Float32Array(W * H);
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) ramp[y * W + x] = 100 * x; // 100 m a pixel east
    const g = terrainGrade(ramp, W, H, latTop);
    const at = (lat: number) => g[Math.round(projectY(lat, W, H, latTop)) * W + 180]!;
    expect(at(0)).toBeCloseTo(100 / 2446, 2);
    expect(at(60)).toBeGreaterThan(at(0) * 1.8); // the same 100 m over a narrower pixel
  });

  it("forestPatternCheck measures the correlation and the steep share of the forest", () => {
    const [W, H, latTop] = [360, 180, 85];
    const land = new Float32Array(W * H).fill(1);
    const heights = new Float32Array(W * H).fill(100);
    const before = new Float32Array(W * H * 4);
    const after = new Float32Array(W * H * 4);
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const i = y * W + x;
        before[4 * i] = x < W / 2 ? 255 : 0; // modern woods in the west half
        after[4 * i] = x < W / 2 ? 255 : 0; // the same woods: correlation 1
      }
    }
    const win = [{ name: "t", west: -180, east: 180, south: -90, north: 90 }];
    const [s] = forestPatternCheck(before, after, heights, land, W, H, latTop, win);
    expect(s!.corr).toBeCloseTo(1, 3);
    expect(s!.steepBefore).toBe(0); // flat ground
    expect(s!.steepAfter).toBe(0);
  });

  it("resampleHydeToCover maps the equirectangular HYDE grid onto the Miller cover by latitude", () => {
    const [w, h] = [360, 180];
    const crop = new Float32Array(w * h);
    for (let y = 0; y < h; y++) {
      const lat = 90 - (y + 0.5);
      for (let x = 0; x < w; x++) crop[y * w + x] = lat >= 0 ? 1 : 0;
    }
    const hyde = { crop, graze: new Float32Array(w * h), w, h };
    const [W, H, latTop] = [2048, 1024, 85];
    const out = resampleHydeToCover(hyde, W, H, latTop, 1);
    const at = (lat: number) => out.crop[Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(10, W))]!;
    expect(at(40)).toBeGreaterThan(0.9);
    expect(at(-40)).toBeLessThan(0.1);
  });

  it("cover1490 with HYDE applies HYDE crop/forest everywhere and keeps part 2's forest on the Mediterranean", () => {
    const [W, H, latTop] = [4096, 2048, 85];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 0.6 * 255;
      cover[4 * i + 1] = 0;
      cover[4 * i + 2] = 0.3 * 255;
      cover[4 * i + 3] = 255;
    }
    const heights = new Float32Array(W * H).fill(300);
    const land = new Float32Array(W * H).fill(1);
    const sx0 = Math.floor(projectX(-6, W));
    const sx1 = Math.ceil(projectX(28, W));
    const sy0 = Math.floor(projectY(44, W, H, latTop));
    const sy1 = Math.ceil(projectY(35.5, W, H, latTop));
    for (let y = sy0; y <= sy1; y++) for (let x = sx0; x <= sx1; x++) land[y * W + x] = -1;
    const hyde = { crop: new Float32Array(W * H).fill(0.1), graze: new Float32Array(W * H).fill(0.2) };
    const out = cover1490(cover, heights, land, W, H, latTop, [], hyde);
    const idx = (lon: number, lat: number) => Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(lon, W));
    // Ligurian coast (just north of the sea): part 2's altitude forest (~0.23), not HYDE's residual (0.7) — no double
    // cut — and the crop follows HYDE (0.1).
    expect(out[4 * idx(9, 45)]! / 255).toBeCloseTo(0.23, 1);
    expect(out[4 * idx(9, 45) + 2]! / 255).toBeCloseTo(0.1, 1);
    // Atlantic Iberia (off the Mediterranean belt): HYDE's forest = not-bare - crop - graze = 0.7.
    expect(out[4 * idx(-9, 40)]! / 255).toBeCloseTo(0.7, 1);
    expect(out[4 * idx(-9, 40) + 2]! / 255).toBeCloseTo(0.1, 1);
  }, 30000);

  it("areaMean averages a field over land in an area box", () => {
    const [W, H, latTop] = [4096, 2048, 85];
    const field = new Float32Array(W * H);
    const heights = new Float32Array(W * H);
    const land = new Float32Array(W * H);
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const lon = unprojectLon(x, W);
        const lat = unprojectLat(y, W, H, latTop);
        land[y * W + x] = 1;
        field[y * W + x] = lon >= 8 && lon < 11 && lat >= 43 && lat < 46 ? 0.4 : 0;
      }
    }
    const area: (typeof AREAS)[number] = { name: "t", west: 9, east: 10, south: 44, north: 45 };
    expect(areaMean(field, heights, land, W, H, latTop, area)).toBeCloseTo(0.4, 2);
  });

  it("shares reports forest, crops, open and bare over an area", () => {
    const [W, H, latTop] = [16384, 8192, 85];
    const cover = new Float32Array(W * H * 4);
    const heights = new Float32Array(W * H);
    const land = new Float32Array(W * H);
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const lon = unprojectLon(x, W);
        const lat = unprojectLat(y, W, H, latTop);
        const i = y * W + x;
        land[i] = 1;
        heights[i] = 0;
        // A 3-degree square at lon 8.5..11.5, lat 43.5..46.5 is forest; the rest crops.
        const forest = lon >= 8.5 && lon < 11.5 && lat >= 43.5 && lat < 46.5;
        cover[4 * i] = forest ? 255 : 0;
        cover[4 * i + 1] = forest ? 128 : 0;
        cover[4 * i + 2] = forest ? 0 : 255;
        cover[4 * i + 3] = 255;
      }
    }
    const area: (typeof AREAS)[number] = { name: "t", west: 9, east: 10, south: 44, north: 45 };
    const s = shares(cover, heights, land, W, H, latTop, area);
    expect(s.forest).toBeGreaterThan(0.95);
    expect(s.conifer).toBeCloseTo(0.5, 2);
    expect(s.crops).toBeLessThan(0.05);
  });

  it("rasterizeForestRings fills a ring's cells and leaves the rest clear", () => {
    const [W, H] = [360, 180]; // x = lon + 180, y = 90 - lat
    const out = rasterizeForestRings([{ xs: [8, 12, 13, 12, 8, 7], ys: [44, 44, 45, 46, 46, 45], forest: 0.7 }], W, H);
    const cell = (lon: number, lat: number) => Math.floor(((90 - lat) / 180) * H) * W + Math.floor(((lon + 180) / 360) * W);
    expect(out[cell(10, 45)]).toBeCloseTo(0.7, 5); // a cell clearly inside
    expect(out[cell(0, 0)]).toBe(0);
    expect(out[cell(50, 45)]).toBe(0);
  });

  it("rasterizeAnthrome1500 maps each record's AD 1500 class to its woodland share", () => {
    const [W, H] = [360, 180];
    const shp = makeShp([
      [
        [8, 44],
        [12, 44],
        [13, 45],
        [12, 46],
        [8, 46],
        [7, 45],
      ], // record 0 -> wild woodlands (61) -> 1.0
      [
        [28, 4],
        [32, 4],
        [33, 5],
        [32, 6],
        [28, 6],
        [27, 5],
      ], // record 1 -> inhabited treeless & barren (54) -> 0
      [
        [10, 20],
        [14, 20],
        [15, 21],
        [14, 22],
        [10, 22],
        [9, 21],
      ], // record 2 -> residential rainfed croplands (32) -> 0.25
    ]);
    const out = rasterizeAnthrome1500(shp, makeCsv([[1, 61], [2, 54], [3, 32]]), W, H);
    const cell = (lon: number, lat: number) => Math.floor(((90 - lat) / 180) * H) * W + Math.floor(((lon + 180) / 360) * W);
    expect(out[cell(10, 45)]).toBeCloseTo(ANTHROME_FOREST[61]!, 5);
    expect(out[cell(30, 5)]).toBe(0); // treeless: no forest
    expect(out[cell(12, 21)]).toBeCloseTo(ANTHROME_FOREST[32]!, 5); // cropland: coppice/hedgerow share
  });

  it("readWoodyMask maps woody / non-woody / nodata to 1 / 0 / 0", async () => {
    const dir = mkdtempSync(join(tmpdir(), "woody-"));
    const file = join(dir, "woody.tif");
    writeFileSync(file, Buffer.from(await writeArrayBuffer(Float32Array.from([1, 0, -1, 1, 0]), { width: 5, height: 1 })));
    const out = await readWoodyMask(file);
    expect(out[0]).toBe(1);
    expect(out[1]).toBe(0);
    expect(out[2]).toBe(0); // nodata -> 0
    expect(out[3]).toBe(1);
    expect(out[4]).toBe(0);
  });

  it("cover1490 clears treeless and steppe cells (anthrome wood x woody cap)", () => {
    const [W, H, latTop] = [1024, 512, 85];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 0.6 * 255;
      cover[4 * i + 1] = 0;
      cover[4 * i + 2] = 0.3 * 255;
      cover[4 * i + 3] = 255;
    }
    const heights = new Float32Array(W * H).fill(300);
    const land = new Float32Array(W * H).fill(1); // all land: the Mediterranean weight is 0 everywhere
    const crop = new Float32Array(W * H).fill(0.1);
    const graze = new Float32Array(W * H).fill(0.2);
    const wood = new Float32Array(W * H).fill(1); // all woodland
    const woody = new Float32Array(W * H).fill(1);
    const mid = 256 * W + 512;
    const out = cover1490(cover, heights, land, W, H, latTop, [], { crop, graze, wood, woody });
    // Woodland: forest = not-bare - crop - grazing = 1 - 0.1 - 0.2 = 0.7.
    expect(out[4 * mid]! / 255).toBeCloseTo(0.7, 1);
    // The crop stays at HYDE's cropland.
    expect(out[4 * mid + 2]! / 255).toBeCloseTo(0.1, 1);
    // Treeless land: forest cleared, the crop stays.
    wood.fill(0);
    const outTreeless = cover1490(cover, heights, land, W, H, latTop, [], { crop, graze, wood, woody });
    expect(outTreeless[4 * mid]! / 255).toBeCloseTo(0, 1);
    expect(outTreeless[4 * mid + 2]! / 255).toBeCloseTo(0.1, 1);
    // Steppe: woody = 0 on the woodland cell -> forest cleared by the biome cap.
    wood.fill(1);
    woody.fill(0);
    const outSteppe = cover1490(cover, heights, land, W, H, latTop, [], { crop, graze, wood, woody });
    expect(outSteppe[4 * mid]! / 255).toBeCloseTo(0, 1);
  }, 30000);
});
