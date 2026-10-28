import type { Polygon } from "geojson";
import { describe, expect, it } from "vitest";
import type { District } from "./districts.ts";
import { cutBySeeds } from "./subregions.ts";
import { areaKm2 } from "./sphere.ts";

const square = (w: number, s: number, e: number, n: number): Polygon => ({
  type: "Polygon",
  coordinates: [[[w, s], [e, s], [e, n], [w, n], [w, s]]],
});

describe("cutBySeeds", () => {
  it("gives each seed the part of the shape nearest it, and nothing outside the shape", async () => {
    const shape = square(30, 38, 32, 40);
    const parts = await cutBySeeds(shape, "anatolia", [
      { id: "west", name: "West", at: [30.5, 39] },
      { id: "east", name: "East", at: [31.5, 39] },
    ]);
    expect(parts.map((p) => p.properties)).toEqual([
      { id: "west", region: "anatolia" },
      { id: "east", region: "anatolia" },
    ]);
    const [west, east] = parts.map((p) => areaKm2(p.geometry));
    // Within 1%: the area is measured along great circles, and the parts' edges are split where the shape's aren't.
    expect(Math.abs(west! + east! - areaKm2(shape)) / areaKm2(shape)).toBeLessThan(0.01);
    expect(west! / east!).toBeCloseTo(1, 1);
  });

  it("shapes a subregion with more points, and works across 180°", async () => {
    const shape = square(178, 60, 180, 62);
    const parts = await cutBySeeds(shape, "chukotka", [
      { id: "a", name: "A", at: [178.5, 61] },
      { id: "b", name: "B", at: [179.5, 61], more: [[179.5, 61.8]] },
    ]);
    expect(parts).toHaveLength(2);
    const [a, b] = parts.map((p) => areaKm2(p.geometry));
    expect(Math.abs(a! + b! - areaKm2(shape)) / areaKm2(shape)).toBeLessThan(0.01);
    expect(b!).toBeGreaterThan(a!); // its extra point to the north-east pulls more of the shape its way
  });

  it("hands each district whole to its nearest seed, or to the seed that names it", async () => {
    const shape = square(30, 38, 32, 40);
    // The districts' border runs at 30.8°E, not halfway between the seeds at 31°E.
    const district = (id: string, w: number, e: number): District => ({
      type: "Feature",
      properties: { id, name: id, iso: "TUR", adm1: "unit", km2: 0, at: [(w + e) / 2, 39] },
      geometry: square(w, 38, e, 40),
    });
    const districts = [district("d1", 30, 30.8), district("d2", 30.8, 32)];
    const seeds = [
      { id: "west", name: "West", at: [30.5, 39] as [number, number] },
      { id: "east", name: "East", at: [31.5, 39] as [number, number] },
    ];
    const parts = await cutBySeeds(shape, "anatolia", seeds, districts);
    const area = new Map(parts.map((p) => [p.properties.id, areaKm2(p.geometry) / areaKm2(shape)]));
    expect(area.get("west")).toBeCloseTo(0.4, 2);
    expect(area.get("east")).toBeCloseTo(0.6, 2);

    const named = await cutBySeeds(shape, "anatolia", [{ ...seeds[0]!, districts: ["d2"] }, seeds[1]!], districts);
    expect(named.map((p) => p.properties.id)).toEqual(["west"]);
  });
});
