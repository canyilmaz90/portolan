import type { Polygon } from "geojson";
import { describe, expect, it } from "vitest";
import type { District } from "./districts.ts";
import { cutBySeeds, dropStrays } from "./subregions.ts";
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

describe("dropStrays", () => {
  const part = (id: string, region: string, geometry: Polygon) => ({ type: "Feature" as const, properties: { id, region }, geometry });
  // Two counties side by side; west has a scrap inside east's land, and an island off the coast.
  const west = { type: "Polygon" as const, coordinates: [[[30, 38], [31, 38], [31, 39], [30, 39], [30, 38]]] };
  const east = {
    type: "Polygon" as const,
    coordinates: [
      [[31, 38], [32, 38], [32, 39], [31, 39], [31, 38]],
      [[31.5, 38.5], [31.5, 38.6], [31.6, 38.6], [31.6, 38.5], [31.5, 38.5]],
    ],
  };
  const scrap = square(31.5, 38.5, 31.6, 38.6);
  const island = square(29, 38.2, 29.2, 38.4);

  it("hands a scrap inside another's land to it, and keeps islands", async () => {
    const { parts, strays } = await dropStrays([part("west", "a", west), part("west", "a", scrap), part("west", "a", island), part("east", "b", east)]);
    expect(strays).toHaveLength(1);
    expect(strays[0]).toMatchObject({ from: "west", to: "east" });
    const km2 = (id: string) => parts.filter((p) => p.properties.id === id).reduce((sum, p) => sum + areaKm2(p.geometry), 0);
    expect(km2("east")).toBeCloseTo(areaKm2(square(31, 38, 32, 39)), -1);
    expect(km2("west")).toBeCloseTo(areaKm2(west) + areaKm2(island), -1);
    expect(parts.find((p) => p.properties.id === "east" && areaKm2(p.geometry) < 200)?.properties.region).toBe("b");
  });

  it("keeps a scrap in its region when asked to", async () => {
    const { strays } = await dropStrays([part("west", "a", west), part("west", "a", scrap), part("east", "b", east)], { sameRegion: true });
    expect(strays).toHaveLength(0);
  });

  it("moves a big enclosed piece only within its realm", async () => {
    // A 1° square of west's inside east's land: well over the size a rule may move across realms.
    const wide = { type: "Polygon" as const, coordinates: [[[30, 38], [31, 38], [31, 41], [30, 41], [30, 38]]] };
    const around = {
      type: "Polygon" as const,
      coordinates: [
        [[31, 38], [34, 38], [34, 41], [31, 41], [31, 38]],
        [[32, 39], [32, 40], [33, 40], [33, 39], [32, 39]],
      ],
    };
    const inside = square(32, 39, 33, 40);
    const parts = [part("west", "a", wide), part("west", "a", inside), part("east", "b", around)];
    expect((await dropStrays(parts, { realms: new Map([["a", "x"], ["b", "y"]]) })).strays).toHaveLength(0);
    expect((await dropStrays(parts, { realms: new Map([["a", "x"], ["b", "x"]]) })).strays).toHaveLength(1);
  });

  it("cuts a spike off where it hangs by a thread, and hands it to a neighbor", async () => {
    // West runs half a kilometre wide and 40 km long between east's two halves.
    const spiked = {
      type: "Polygon" as const,
      coordinates: [[[30, 38], [31, 38], [31, 38.5], [31.5, 38.5], [31.5, 38.505], [31, 38.505], [31, 39], [30, 39], [30, 38]]],
    };
    const south = { type: "Polygon" as const, coordinates: [[[31, 38], [32, 38], [32, 38.5], [31, 38.5], [31, 38]]] };
    const north = { type: "Polygon" as const, coordinates: [[[31, 38.505], [31.5, 38.505], [31.5, 38.5], [32, 38.5], [32, 39], [31, 39], [31, 38.505]]] };
    const { parts, strays } = await dropStrays([part("west", "a", spiked), part("south", "b", south), part("north", "b", north)]);
    expect(strays).toHaveLength(1);
    expect(strays[0]!.from).toBe("west");
    // The spike's 24 km² went; the rest of west stayed.
    expect(strays[0]!.km2).toBe(24);
    const km2 = (id: string) => parts.filter((p) => p.properties.id === id).reduce((sum, p) => sum + areaKm2(p.geometry), 0);
    expect(areaKm2(spiked) - km2("west")).toBeCloseTo(24, 0);
  });

  it("never moves the piece with a subregion's seat", async () => {
    const seats = new Map([["west", [[31.55, 38.55] as [number, number]]]]);
    const { strays } = await dropStrays([part("west", "a", west), part("west", "a", scrap), part("east", "b", east)], { seats });
    expect(strays).toHaveLength(0);
  });
});
