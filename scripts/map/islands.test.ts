import type { Feature, FeatureCollection, MultiPolygon, Polygon } from "geojson";
import { describe, expect, it } from "vitest";
import { polygonsOf, type Ring } from "./geom.ts";
import { assembleLand, groupNearby, MIN_ISLAND_KM2, outline, selectIslands } from "./islands.ts";
import { areaKm2, KM_PER_DEG } from "./sphere.ts";

/** A square island `km` on a side, its south-west corner at lon/lat (near the equator, so km are even). */
const square = (lon: number, lat: number, km: number): Ring => {
  const d = km / KM_PER_DEG;
  return [[lon, lat], [lon + d, lat], [lon + d, lat + d], [lon, lat + d], [lon, lat]];
};
const kmEast = (km: number) => km / KM_PER_DEG;
const land = (regions: Record<string, Ring[][]>): FeatureCollection<Polygon | MultiPolygon, { id: string }> => ({
  type: "FeatureCollection",
  features: Object.entries(regions).map(([id, coordinates]): Feature<MultiPolygon, { id: string }> => ({
    type: "Feature",
    properties: { id },
    geometry: { type: "MultiPolygon", coordinates },
  })),
});

describe("islands", () => {
  it("groups a region's islands that lie close together, across 180° too, but not another region's", () => {
    const group = groupNearby(
      [
        { region: "a", rings: [square(0, 0, 2)] },
        { region: "a", rings: [square(kmEast(12), 0, 2)] }, // 10 km away
        { region: "a", rings: [square(kmEast(60), 0, 2)] }, // 46 km away from the last
        { region: "b", rings: [square(kmEast(-6), 0, 2)] }, // close, but another region's
        { region: "a", rings: [square(180 - kmEast(7), 0, 2)] },
        { region: "a", rings: [square(-180 + kmEast(5), 0, 2)] }, // 5 km across the seam
      ],
      20,
    );
    expect(group[1]).toBe(group[0]);
    expect(group[2]).not.toBe(group[0]);
    expect(group[3]).not.toBe(group[0]);
    expect(group[5]).toBe(group[4]);
  });

  it("outlines an atoll as one island, lagoon and all", () => {
    const islets = Array.from({ length: 8 }, (_, k) => {
      const [x, y] = [10 * Math.cos((k * Math.PI) / 4), 10 * Math.sin((k * Math.PI) / 4)];
      return square(kmEast(x), kmEast(y), 0.5);
    });
    const [atoll] = outline([islets]);
    // The hull of eight islets on a 10 km circle is about an octagon (2√2·r² ≈ 283 km², a little more with the
    // islets' own size), lagoon included.
    expect(atoll!.km2).toBeGreaterThan(283);
    expect(atoll!.km2).toBeLessThan(330);
    expect(areaKm2({ type: "Polygon", coordinates: [atoll!.ring] })).toBeGreaterThan(atoll!.km2); // rounded outward
  });

  it("drops small islands, draws a far group of them as one, and keeps exclaves", async () => {
    const islets = Array.from({ length: 8 }, (_, k) => square(5 + kmEast(10 * Math.cos((k * Math.PI) / 4)), kmEast(10 * Math.sin((k * Math.PI) / 4)), 0.5));
    const selected = selectIslands(
      land({
        main: [
          [square(0, 0, 100)],
          [square(kmEast(110), 0, 3)], // a small island 10 km off the coast: inside its coastal waters
          [square(-3, 0, 4)], // a small island alone, far out
          ...islets.map((ring) => [ring]), // an atoll, far out
        ],
        exclave: [[square(kmEast(100), 0, 3)]], // small, but it shares main's corner: on land, not an island
      }),
    );
    expect(selected).toMatchObject({ small: 10 });
    const atoll = selected.parts.find((p) => p.outline)!;
    expect(atoll.landKm2).toBeCloseTo(8 * 0.25, 1); // the islets' real land, not the outline's
    const result = await assembleLand(selected.parts);
    const parts = (id: string) => polygonsOf(result.features.find((f) => f.properties.id === id)!.geometry);
    const sizes = parts("main").map((rings) => areaKm2({ type: "Polygon", coordinates: rings }));
    expect(sizes).toHaveLength(2); // the mainland and the atoll
    expect(Math.min(...sizes)).toBeGreaterThan(MIN_ISLAND_KM2);
    expect(parts("exclave")).toHaveLength(1);
  });
});
