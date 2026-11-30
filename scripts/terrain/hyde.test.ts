import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { writeArrayBuffer } from "geotiff";
import {
  AREAS,
  areaMean,
  atlanticWeight,
  blur,
  coniferKeep,
  cover1490,
  distanceToSea,
  HYDE_BAND_1500,
  inverseMiller,
  latitudeWeight,
  mediterraneanSea,
  miller,
  projectX,
  projectY,
  rasterizeMarshes,
  readHyde1500,
  resampleHydeToCover,
  shares,
  slopeField,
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
});
