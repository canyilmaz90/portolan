import type { Feature, LineString, Polygon, Position } from "geojson";
import { describe, expect, it } from "vitest";
import { containsPoint } from "./geom.ts";
import { extractEditablePolygons, findRuledRuns, recutRuledBorders, runWatershedDijkstra } from "./recut.ts";
import { areaKm2 } from "./sphere.ts";
import type { Grid } from "./terrain-stats.ts";
import type { RiverProps } from "./water.ts";

const rect = (w: number, s: number, e: number, n: number): Polygon => ({
  type: "Polygon",
  coordinates: [[[w, s], [e, s], [e, n], [w, n], [w, s]]],
});

describe("findRuledRuns", () => {
  it("detects long 2-point segments and subdivided parallels", () => {
    const twoPt: Position[] = [[25, 22], [25, 27]];
    expect(findRuledRuns(twoPt)).toHaveLength(1);

    // A 300 km parallel subdivided every 0.25 degrees (0 km deviation).
    const parallel: Position[] = Array.from({ length: 13 }, (_, i) => [25 + i * 0.25, 22]);
    const runs = findRuledRuns(parallel);
    expect(runs).toHaveLength(1);
    expect(runs[0]![0]).toBe(0);
    expect(runs[0]![1]).toBe(12);
  });

  it("ignores naturally winding borders", () => {
    // A winding river border with ~6 km bends every ~10 km.
    const winding: Position[] = Array.from({ length: 20 }, (_, i) => [
      10 + i * 0.08,
      45 + Math.sin(i * 1.1) * 0.06,
    ]);
    expect(findRuledRuns(winding)).toHaveLength(0);
  });
});

describe("runWatershedDijkstra and extractEditablePolygons", () => {
  it("pulls a border onto a curved river barrier and extracts gap-free shared-arc polygons", () => {
    const [w, h] = [60, 40];
    const orig = new Int32Array(w * h).fill(-1);
    const editable = new Uint8Array(w * h);
    const barrier = new Uint8Array(w * h);
    // Land block x in [5..54], y in [5..34]: county 0 on west (x < 30), county 1 on east (x >= 30).
    for (let y = 5; y < 35; y++) {
      for (let x = 5; x < 55; x++) {
        orig[y * w + x] = x < 30 ? 0 : 1;
        if (x >= 18 && x < 42) editable[y * w + x] = 1;
      }
    }
    // Curved river barrier lying to the EAST of x=30 (at x = 35 + round(2 * sin(...))).
    for (let y = 5; y < 35; y++) {
      const rx = 35 + Math.round(2 * Math.sin(y * 0.3));
      barrier[y * w + rx] = 200;
      barrier[y * w + rx + 1] = 200;
    }
    const next = runWatershedDijkstra(w, h, orig, editable, barrier, false, false);
    // Because the river is at x~35, county 0 expands right up to the river (x=33,34), while county 1 stops behind it.
    expect(next[20 * w + 33]).toBe(0);
    expect(next[20 * w + 38]).toBe(1);

    const { mask, byCounty } = extractEditablePolygons(w, h, editable, next, 4);
    expect(mask.coordinates.length).toBeGreaterThan(0);
    expect(byCounty.size).toBe(2);
    const sumArea = [...byCounty.values()].reduce((s, g) => s + areaKm2(g), 0);
    expect(Math.abs(sumArea - areaKm2(mask)) / areaKm2(mask)).toBeLessThan(0.01);
  });
});

describe("recutRuledBorders", () => {
  it("recuts a ruled border onto a nearby river while preserving seats and total landmass area", async () => {
    // Small coarse grid covering the whole world (360 x 180 = 1° per cell) so the unit test is instant.
    const [w, h] = [720, 360];
    const heights: Grid = { w, h, height: new Float32Array(w * h).fill(200) };
    // Two rectangular counties meeting along a straight meridian at 10°E, from 30°N to 34°N.
    const parts = [
      { type: "Feature" as const, properties: { id: "west", region: "r1" }, geometry: rect(6, 30, 10, 34) },
      { type: "Feature" as const, properties: { id: "east", region: "r2" }, geometry: rect(10, 30, 14, 34) },
    ];
    const seats = new Map<string, [number, number][]>([
      ["west", [[7.5, 32]]],
      ["east", [[12.5, 32]]],
    ]);
    const realms = new Map([["r1", "a"], ["r2", "b"]]);
    // A winding river running roughly along 10.6°E through the editable corridor.
    const river: Feature<LineString, RiverProps> = {
      type: "Feature",
      properties: { name: "Test River", rank: 2, w: 1.0 },
      geometry: {
        type: "LineString",
        coordinates: Array.from({ length: 17 }, (_, i) => [10.6 + Math.sin(i * 0.7) * 0.25, 29.8 + i * 0.28]),
      },
    };
    const origArea = parts.reduce((s, p) => s + areaKm2(p.geometry), 0);
    const res = await recutRuledBorders(parts, heights, [river], seats, realms);
    expect(res.ruledRuns).toBeGreaterThan(0);
    expect(res.changedCells).toBeGreaterThan(0);

    const byId = new Map(res.parts.map((p) => [p.properties.id, p.geometry]));
    expect(containsPoint(byId.get("west")!, [7.5, 32])).toBe(true);
    expect(containsPoint(byId.get("east")!, [12.5, 32])).toBe(true);
    const newArea = res.parts.reduce((s, p) => s + areaKm2(p.geometry), 0);
    expect(Math.abs(newArea - origArea) / origArea).toBeLessThan(0.01);
    // West expanded toward the river on the east side.
    expect(areaKm2(byId.get("west")!)).toBeGreaterThan(areaKm2(parts[0]!.geometry));
  });
});
