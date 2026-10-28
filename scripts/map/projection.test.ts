import { describe, expect, it } from "vitest";
import { insideFrame, latitudeAt, parallel, project, unproject, WORLD_BOUNDS, WORLD_WIDTH, worldOutline, wrapLon } from "./projection.ts";

describe("Equal Earth projection in map units", () => {
  it("spans WORLD_WIDTH along the equator, 10 units per degree there", () => {
    expect(project(179.999999, 0)[0]).toBeCloseTo(WORLD_WIDTH / 2, 3);
    expect(project(-180, 0)[0]).toBeCloseTo(-WORLD_WIDTH / 2);
    expect(project(1, 0)[0]).toBeCloseTo(10);
    expect(parallel(0).dx).toBeCloseTo(10);
  });

  it("has north up (smaller y), the equator at y = 0, and flat poles shorter than the equator", () => {
    expect(project(0, 0)[1]).toBeCloseTo(0);
    expect(project(0, 60)[1]).toBeLessThan(project(0, 30)[1]);
    expect(WORLD_BOUNDS[1]).toBeCloseTo(parallel(90).y);
    expect(WORLD_BOUNDS[3]).toBeCloseTo(-WORLD_BOUNDS[1]);
    expect(parallel(90).dx / parallel(0).dx).toBeCloseTo(0.5925, 3);
  });

  it("is equal-area: map area of a lon/lat cell is proportional to its area on the sphere", () => {
    // Shoelace area of the projected cell outline, densified along its meridians.
    const cell = (lon: number, lat: number) => {
      const ring: [number, number][] = [];
      for (let i = 0; i <= 20; i++) ring.push(project(lon, lat + i / 2));
      for (let i = 20; i >= 0; i--) ring.push(project(lon + 10, lat + i / 2));
      let twice = 0;
      ring.forEach(([x, y], i) => {
        const [nx, ny] = ring[(i + 1) % ring.length]!;
        twice += x * ny - nx * y;
      });
      return Math.abs(twice) / 2;
    };
    const sphere = (lat: number) => Math.sin(((lat + 10) * Math.PI) / 180) - Math.sin((lat * Math.PI) / 180);
    const ratio = (lon: number, lat: number) => cell(lon, lat) / sphere(lat);
    expect(ratio(160, 60) / ratio(0, 0)).toBeCloseTo(1, 3);
    expect(ratio(-90, -50) / ratio(0, 0)).toBeCloseTo(1, 3);
    expect(ratio(150, 80) / ratio(0, 0)).toBeCloseTo(1, 3);
  });

  it("turns the world around a movable central meridian", () => {
    expect(project(100, 40, 100)[0]).toBeCloseTo(0);
    expect(project(-170, 0, 170)[0]).toBeCloseTo(200); // 20° east of 170°E, across the date line
    expect(project(30, 50, 20)).toEqual(project(10, 50));
    expect(wrapLon(190)).toBeCloseTo(-170);
    expect(wrapLon(-180)).toBe(-180);
  });

  it("round-trips through unproject, for any central meridian", () => {
    for (const [lon, lat] of [[28.98, 41.01], [-77.04, -12.05], [139.7, 35.7], [0, 89.9], [179.9, -89.9]] as const) {
      for (const center of [0, 120, -175]) {
        const [l2, p2] = unproject(...project(lon, lat, center), center);
        expect(l2).toBeCloseTo(lon, 9);
        expect(p2).toBeCloseTo(lat, 9);
      }
    }
    expect(latitudeAt(WORLD_BOUNDS[1])).toBeCloseTo(90, 6);
  });

  it("knows which map points are on the globe", () => {
    expect(insideFrame(0, 0)).toBe(true);
    expect(insideFrame(1790, 0)).toBe(true);
    expect(insideFrame(1790, -700)).toBe(false); // beyond the edge meridian at high latitude
    expect(insideFrame(0, WORLD_BOUNDS[1] - 1)).toBe(false);
  });

  it("outlines the frame as a closed ring through both edge meridians and the poles", () => {
    const ring = worldOutline();
    expect(ring[0]).toEqual(ring[ring.length - 1]);
    expect(Math.max(...ring.map(([x]) => x))).toBeCloseTo(WORLD_WIDTH / 2, 0);
    expect(Math.min(...ring.map(([, y]) => y))).toBeCloseTo(WORLD_BOUNDS[1]);
    expect(Math.max(...ring.map(([, y]) => y))).toBeCloseTo(WORLD_BOUNDS[3]);
  });
});
