import type { Polygon, Position } from "geojson";
import { describe, expect, it } from "vitest";
import { containsPoint, convexHull, disc, edgeSpans, polygonArea, samplePolyline, spansOverlap } from "./geom.ts";

const square = (x0: number, y0: number, x1: number, y1: number) => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
  [x0, y0],
];

describe("geom", () => {
  it("computes polygon area minus holes", () => {
    expect(polygonArea([square(0, 0, 10, 10), square(2, 2, 4, 4)])).toBe(96);
  });

  it("tests points against polygons with holes", () => {
    const donut: Polygon = { type: "Polygon", coordinates: [square(0, 0, 10, 10), square(2, 2, 4, 4)] };
    expect(containsPoint(donut, [1, 1])).toBe(true);
    expect(containsPoint(donut, [3, 3])).toBe(false);
    expect(containsPoint(donut, [11, 5])).toBe(false);
  });

  it("finds the convex hull of points", () => {
    const hull = convexHull([[0, 0], [4, 0], [2, 1], [4, 4], [0, 4], [2, 3], [1, 2]]);
    expect(hull).toEqual([[0, 0], [4, 0], [4, 4], [0, 4]]);
    expect(polygonArea([[...hull, hull[0]!]])).toBeCloseTo(16);
    expect(polygonArea([disc([0, 0], 3, 64)])).toBeCloseTo(Math.PI * 9, 0);
  });

  it("samples a polyline at a fixed step", () => {
    const pts = samplePolyline([[0, 0], [10, 0], [10, 5]], 4);
    expect(pts).toEqual([[0, 0], [4, 0], [8, 0], [10, 2]]);
  });

  it("finds boundary spans on a line and matches them across the seam", () => {
    const onLine = (x: number) => (p: Position) => (Math.abs(p[0]! - x) < 1e-6 ? p[1]! : null);
    const left: Polygon = { type: "Polygon", coordinates: [square(-1800, 0, -1790, 10)] };
    const right: Polygon = { type: "Polygon", coordinates: [square(1790, 5, 1800, 20)] };
    expect(edgeSpans(left, onLine(-1800))).toEqual([[0, 10]]);
    expect(spansOverlap(edgeSpans(left, onLine(-1800)), edgeSpans(right, onLine(1800)))).toBe(true);
    expect(spansOverlap([[0, 10]], [[10, 20]])).toBe(false);
  });
});
