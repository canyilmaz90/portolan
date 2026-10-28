import { describe, expect, it } from "vitest";
import { decodeHeight, encodeHeight, MAX_HEIGHT_M, TERRAIN_LEVELS, TILE_PX, tileDegrees, tileGrid } from "./terrain.ts";

describe("terrain tiles", () => {
  it("tile the world at every level, the finest at the sources' 21600 x 10800", () => {
    for (let level = 0; level < TERRAIN_LEVELS; level++) {
      const { cols, rows } = tileGrid(level);
      expect(cols * tileDegrees(level)).toBe(360);
      expect(rows * tileDegrees(level)).toBe(180);
    }
    const finest = tileGrid(TERRAIN_LEVELS - 1);
    expect([finest.cols * TILE_PX, finest.rows * TILE_PX]).toEqual([21600, 10800]);
  });

  it("store heights in 8 bits, finer in the lowlands than on the peaks", () => {
    expect(encodeHeight(-400)).toBe(0);
    expect(encodeHeight(MAX_HEIGHT_M + 100)).toBe(255);
    for (const m of [10, 200, 1000, 3000, 8000]) expect(Math.abs(decodeHeight(encodeHeight(m)) - m)).toBeLessThan(Math.max(5, m * 0.02));
    expect(decodeHeight(1) - decodeHeight(0)).toBeLessThan(decodeHeight(255) - decodeHeight(254));
  });
});
