import { describe, expect, it } from "vitest";
import { area2, contours, inside, landPolygons, simplifyRing } from "./conform.ts";

/** A field from rows of characters: # land (+1), . sea (-1). */
const field = (rows: string[]) => (x: number, y: number) => (rows[y]![x] === "#" ? 1 : -1);

describe("contours", () => {
  it("rings a lone pixel of land clockwise, through the midpoints between it and its neighbors", () => {
    const rings = contours(field(["...", ".#.", "..."]), 3, 3, 1);
    expect(rings).toHaveLength(1);
    const ring = rings[0]!;
    expect(area2(ring)).toBeGreaterThan(0);
    // A diamond round the pixel's center (1.5, 1.5), half a pixel out.
    for (const p of [[1.5, 1], [2, 1.5], [1.5, 2], [1, 1.5]]) expect(ring).toContainEqual(p);
    expect(ring).toHaveLength(4);
  });

  it("follows the bilinear curve more closely when cut finer", () => {
    const rings = contours(field(["...", ".#.", "..."]), 3, 3, 4);
    expect(rings).toHaveLength(1);
    // Every point lies where the bilinear field is 0.
    const f = field(["...", ".#.", "..."]);
    for (const [px, py] of rings[0]!) {
      const [x, y] = [px - 0.5, py - 0.5];
      const [bx, by] = [Math.floor(x), Math.floor(y)];
      const [s, t] = [x - bx, y - by];
      const v = (f(bx, by) * (1 - s) + f(bx + 1, by) * s) * (1 - t) + (f(bx, by + 1) * (1 - s) + f(bx + 1, by + 1) * s) * t;
      expect(Math.abs(v)).toBeLessThan(1e-9);
    }
  });

  it("gives a lake inside the land as a counter-clockwise ring, nested in the land's polygon", () => {
    const rows = [".......", ".#####.", ".##.##.", ".#####.", "......."];
    const rings = contours(field(rows), 7, 5, 2);
    expect(rings).toHaveLength(2);
    const polygons = landPolygons(rings);
    expect(polygons).toHaveLength(1);
    expect(polygons[0]).toHaveLength(2);
    expect(area2(polygons[0]![1]!)).toBeLessThan(0);
    expect(inside([3.5, 2.5], polygons[0]![1]!)).toBe(true);
  });

  it("joins land diagonally when the saddle's middle is land, and parts it when it's sea", () => {
    const joined = (x: number, y: number) => [[1, -0.5], [-0.5, 1]][y]![x]!;
    expect(contours((x, y) => (x < 2 && y < 2 ? joined(x, y) : -1), 4, 4, 1)).toHaveLength(1);
    const parted = (x: number, y: number) => [[1, -1.5], [-1.5, 1]][y]![x]!;
    expect(contours((x, y) => (x < 2 && y < 2 ? parted(x, y) : -1), 4, 4, 1)).toHaveLength(2);
  });

  it("closes land at the top edge, and unwraps a ring across the seam", () => {
    const rings = contours(field(["#...#", "#...#", "....."]), 5, 3, 1);
    expect(rings).toHaveLength(1);
    const xs = rings[0]!.map((p) => p[0]);
    expect(Math.max(...xs) - Math.min(...xs)).toBeLessThan(3);
  });
});

describe("simplifyRing", () => {
  it("drops points on straight stretches and keeps corners", () => {
    const square: [number, number][] = [[0, 0], [1, 0], [2, 0], [2, 1], [2, 2], [1, 2], [0, 2], [0, 1]];
    expect(simplifyRing(square, 0.01)).toHaveLength(4);
  });
});
