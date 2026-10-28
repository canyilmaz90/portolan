import type { Position } from "geojson";
import { describe, expect, it } from "vitest";
import { containsPoint } from "./geom.ts";
import { haversineKm } from "./lib.ts";
import { areaKm2, KM_PER_DEG, lineKm, mercatorLat, mercatorY, sampleKm, sphericalVoronoi } from "./sphere.ts";

describe("sphere", () => {
  it("measures lengths and areas in km", () => {
    expect(lineKm([[0, 0], [1, 0]])).toBeCloseTo(KM_PER_DEG);
    expect(lineKm([[10, 60], [11, 60]])).toBeCloseTo(haversineKm([10, 60], [11, 60]), 0);
    // A 10° x 10° cell at 50-60°N, densified along its meridians.
    const ring: Position[] = [];
    for (let lat = 50; lat <= 60; lat += 0.5) ring.push([0, lat]);
    for (let lat = 60; lat >= 50; lat -= 0.5) ring.push([10, lat]);
    ring.push([0, 50]);
    const exact = 6371 ** 2 * ((10 * Math.PI) / 180) * (Math.sin((60 * Math.PI) / 180) - Math.sin((50 * Math.PI) / 180));
    expect(areaKm2({ type: "Polygon", coordinates: [ring] }) / exact).toBeCloseTo(1, 3);
  });

  it("samples a polyline every n km", () => {
    const pts = sampleKm([[0, 0], [1, 0]], 10);
    expect(pts).toHaveLength(12);
    expect(pts[1]![0]).toBeCloseTo(10 / KM_PER_DEG);
  });

  it("round-trips Mercator", () => {
    for (const lat of [-85, -30, 0, 45, 83.6]) expect(mercatorLat(mercatorY(lat))).toBeCloseTo(lat, 9);
  });

  it("gives every point to the cell of its nearest seed (great-circle distance), across the seam and the poles", () => {
    const seeds: [number, number][] = [[10, 70], [130, 50], [-110, 40], [40, -30], [160, -60], [-60, -10], [90, 0], [-170, 10], [175, -20]];
    const cells = sphericalVoronoi(seeds, 0.5);
    expect(Math.max(...cells[0]!.map(([, lat]) => lat!))).toBe(90); // the north pole's cell
    expect(Math.min(...cells[4]!.map(([, lat]) => lat!))).toBe(-90);
    const inCell = (cell: Position[], [lon, lat]: [number, number]) =>
      [-360, 0, 360].some((shift) => containsPoint({ type: "Polygon", coordinates: [cell] }, [lon + shift, lat]));
    for (let lat = -85; lat <= 85; lat += 10) {
      for (let lon = -175; lon < 180; lon += 10) {
        const d = seeds.map((s) => haversineKm(s, [lon, lat])).sort((a, b) => a - b);
        if (d[1]! - d[0]! < 100) continue; // too close to a cell boundary for a densified ring
        const owner = seeds.findIndex((s) => haversineKm(s, [lon, lat]) === d[0]);
        expect(inCell(cells[owner]!, [lon, lat]), `${lon},${lat} in cell ${owner}`).toBe(true);
        for (let k = 0; k < cells.length; k++) if (k !== owner) expect(inCell(cells[k]!, [lon, lat]), `${lon},${lat} not in ${k}`).toBe(false);
      }
    }
  });
});
