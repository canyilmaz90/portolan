import { describe, expect, it } from "vitest";
import {
  AREAS,
  applyLandUse1490,
  coniferKeep,
  cover1490,
  inverseMiller,
  miller,
  projectX,
  projectY,
  rasterizeMarshes,
  shares,
  slopeField,
  treeKeep,
  unprojectLat,
  unprojectLon,
} from "./hyde.ts";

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

  it("cover1490 cuts the reforestation inside Italy but not outside it", () => {
    const [W, H, latTop] = [16384, 8192, 85];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 255;
      cover[4 * i + 1] = 255;
      cover[4 * i + 2] = 0;
      cover[4 * i + 3] = 255;
    }
    const heights = new Float32Array(W * H).fill(400); // below the beech belt
    const land = new Float32Array(W * H).fill(1);
    const out = cover1490(cover, heights, land, W, H, latTop, []);
    const idx = (lon: number, lat: number) => Math.round(projectY(lat, W, H, latTop)) * W + Math.round(projectX(lon, W));
    const liguria = idx(9, 44.3);
    const sahara = idx(10, 25); // outside the region
    expect(out[4 * liguria]).toBeLessThan(255); // reforestation cut
    expect(out[4 * sahara]).toBe(255); // world left alone
  });

  it("applyLandUse1490 rescales the crop share per coarse cell to the target", () => {
    const [W, H] = [8, 4];
    const cover = new Float32Array(W * H * 4);
    for (let i = 0; i < W * H; i++) {
      cover[4 * i] = 0;
      cover[4 * i + 1] = 0;
      cover[4 * i + 2] = 128; // half cropped
      cover[4 * i + 3] = 255;
    }
    const land = new Float32Array(W * H).fill(1);
    const use = { w: 2, h: 1, crop: new Float32Array([0.25, 1.0]), pasture: new Float32Array(2) };
    const out = applyLandUse1490(cover, W, H, land, use);
    // Left half: target crop 0.25 of the cell over its own 0.5, so halved to 64; right half: doubled to 255.
    expect(out[4 * (0 * W + 1) + 2]).toBeCloseTo(64, 0);
    expect(out[4 * (0 * W + 6) + 2]).toBe(255);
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
