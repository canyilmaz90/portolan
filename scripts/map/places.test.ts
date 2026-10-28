import type { Polygon } from "geojson";
import { describe, expect, it } from "vitest";
import type { Ring } from "./geom.ts";
import { namePlaces } from "./places.ts";

const square = (lon: number, lat: number, size: number): Ring => [[lon, lat], [lon + size, lat], [lon + size, lat + size], [lon, lat + size], [lon, lat]];
const area = (name: string, ring: Ring) => ({ name, geometry: { type: "Polygon", coordinates: [ring] } as Polygon });

describe("places", () => {
  const region = {
    id: "sardinia",
    name: "Sardinia and Elba",
    geometry: {
      type: "MultiPolygon" as const,
      coordinates: [[square(0, 0, 2)], [square(0, 3, 1)], [square(5, 0, 0.2)], [square(5.5, 0, 0.2)], [square(9, 9, 0.1)]],
    },
  };

  it("names a region's outlying parts by the most general feature, or a specific one covering the same parts", () => {
    const places = namePlaces(
      [region],
      [
        area("Tyrrhenian Islands", square(-1, -1, 12)), // takes in the main island too: never used
        area("Corsica", square(-0.5, 2.5, 2)),
        area("Northern Group", square(-0.5, 2.5, 3)), // same part as Corsica: the specific name wins
        area("Tuscan Islands", square(4.5, -0.5, 2)), // two islets
        area("Pianosa", square(4.9, -0.1, 0.4)), // one of them: the group name wins
        area("Elba", square(8.5, 8.5, 1)), // already in the region's name
      ],
    );
    expect(places.map((p) => [p.name, p.polygons.length])).toEqual([
      ["Corsica", 1],
      ["Tuscan Islands", 2],
    ]);
  });
});
