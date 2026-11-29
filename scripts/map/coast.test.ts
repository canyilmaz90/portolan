import { describe, expect, it } from "vitest";
import { CoastGrid, coastHash, coastVnoise, coastWander } from "./coast.ts";

describe("coastHash and coastVnoise", () => {
  it("wraps seamlessly across the map width", () => {
    expect(coastHash(0, 100, 6144)).toBe(coastHash(6144, 100, 6144));
    expect(coastHash(-1, 100, 6144)).toBe(coastHash(6143, 100, 6144));
    expect(coastWander(0.25, 1500.5, 8192)).toBeCloseTo(coastWander(8192.25, 1500.5, 8192), 10);
  });

  it("matches golden values shared with Rust and GLSL", () => {
    // Verified identically in crates/mapmesh/src/coast.rs tests.
    expect(coastHash(0, 0, 6144)).toBeCloseTo(0.2921295166015625, 6);
    expect(coastHash(123, 456, 6144)).toBeCloseTo(0.44230884313583374, 6);
    expect(coastVnoise(10.3, 20.7, 6144)).toBeGreaterThan(-1);
    expect(coastVnoise(10.3, 20.7, 6144)).toBeLessThan(1);
  });
});

describe("CoastGrid", () => {
  it("smooths a coarse corner and preserves a narrow 0.5-pixel strait at 2x resolution", () => {
    const mw = 32;
    const mh = 32;
    const cw = mw * 2;
    const ch = mh * 2;
    const bytes = new Uint8Array(cw * ch);
    // Two landmasses separated by a 0.5-map-px strait centered at x = 16.0 (water in [15.75, 16.25]).
    for (let y = 0; y < ch; y++) {
      for (let x = 0; x < cw; x++) {
        const mx = (x + 0.5) / 2;
        const d = Math.abs(mx - 16.0) - 0.25;
        bytes[y * cw + x] = Math.max(0, Math.min(255, Math.round(128 + 12 * d)));
      }
    }
    const grid = new CoastGrid(bytes, cw, ch, mw, mh, 128, 12);
    // Strait centerline remains water (< 0) even after B-spline + wander.
    for (let y = 4; y < mh - 4; y += 0.5) {
      expect(grid.signed(16.0, y)).toBeLessThan(0);
    }
    // Land well away from the strait remains land (> 0).
    expect(grid.signed(10.0, 16.0)).toBeGreaterThan(3);
    expect(grid.signed(22.0, 16.0)).toBeGreaterThan(3);
  });

  it("preserves a small 1.6 x 0.8 map-pixel lake at 2x resolution", () => {
    const mw = 32;
    const mh = 32;
    const cw = mw * 2;
    const ch = mh * 2;
    const bytes = new Uint8Array(cw * ch);
    for (let y = 0; y < ch; y++) {
      for (let x = 0; x < cw; x++) {
        const dx = ((x + 0.5) / 2 - 16.0) / 0.8;
        const dy = ((y + 0.5) / 2 - 16.0) / 0.4;
        const r = Math.hypot(dx, dy);
        // Approximate signed distance to ellipse (positive outside = land, negative inside = water).
        const d = (r - 1.0) * 0.4;
        bytes[y * cw + x] = Math.max(0, Math.min(255, Math.round(128 + 12 * d)));
      }
    }
    const grid = new CoastGrid(bytes, cw, ch, mw, mh, 128, 12);
    expect(grid.signed(16.0, 16.0)).toBeLessThan(-0.1);
    expect(grid.signed(16.0, 14.0)).toBeGreaterThan(0.5);
  });
});
