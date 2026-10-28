import { describe, expect, it } from "vitest";
import type { Ring } from "./geom.ts";
import type { LandPart } from "./islands.ts";
import { detachRemote, type RemoteDecision } from "./remote.ts";
import { KM_PER_DEG } from "./sphere.ts";

const deg = (km: number) => km / KM_PER_DEG;
const square = (lon: number, lat: number, km: number): Ring => [[lon, lat], [lon + deg(km), lat], [lon + deg(km), lat + deg(km)], [lon, lat + deg(km)], [lon, lat]];
const part = (region: string, ring: Ring, landKm2: number): LandPart => ({ region, rings: [ring], landKm2, outline: false });

describe("remote land", () => {
  // A mainland with a chain of islands (hops under 300 km), and three islands far out.
  const parts = [
    part("main", square(0, 0, 300), 90_000),
    part("main", square(deg(500), 0, 20), 400), // 200 km off the coast
    part("main", square(deg(700), 0, 20), 400), // 180 km on from that one: still within reach
    part("main", square(deg(2000), 0, 40), 1600),
    part("main", square(deg(-1500), 0, 10), 100),
    part("main", square(0, deg(1500), 10), 100),
    part("ice", square(deg(-3000), 0, 10), 100),
  ];
  const decide = (decisions: RemoteDecision[]) =>
    detachRemote(parts, decisions, () => "europe", new Set(["main", "ice", "neighbor"]), (id) => id === "ice");

  it("asks for a decision on every remote group, but not on chains within reach or skipped regions", () => {
    const { problems } = decide([]);
    expect(problems).toHaveLength(3);
    expect(problems.every((p) => p.startsWith("main: remote land") && p.endsWith("has no decision"))).toBe(true);
  });

  it("gives remote land a region of its own, leaves it unplayable, or sends it to another region", () => {
    const result = decide([
      { name: "Far Isle", at: [deg(2020), deg(20)], to: "own" },
      { name: "Lonely Rock", at: [deg(-1495), deg(5)], to: "unplayable", continent: "antarctica" },
      { name: "North Rock", at: [0, deg(1450)], to: "neighbor" }, // 50 km off the island: close enough
    ]);
    expect(result.problems).toEqual([]);
    expect(result.parts.map((p) => p.region)).toEqual(["main", "main", "main", "far-isle", "lonely-rock", "neighbor", "ice"]);
    expect(result.regions).toEqual([
      { id: "far-isle", name: "Far Isle", continent: "europe", playable: true },
      { id: "lonely-rock", name: "Lonely Rock", continent: "antarctica", playable: false },
    ]);
    expect(result.moved).toContainEqual({ from: "main", to: "far-isle", km2: 1600 });
  });

  it("reports decisions that match nothing", () => {
    const { problems } = decide([{ name: "Nowhere", at: [deg(-800), deg(-800)], to: "keep" }]);
    expect(problems).toContain('decision "Nowhere" at [' + [deg(-800), deg(-800)].join(", ") + "] matches no remote land");
  });
});
