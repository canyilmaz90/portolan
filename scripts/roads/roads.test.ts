import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { zstdDecompressSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { project as placesProject, unproject as placesUnproject } from "../places/ground.ts";
import { HAND, OUT, RAW, TOLERANCE } from "./build.ts";
import { decode, encode, MAGIC, namedHas, type Roads } from "./format.ts";
import { handPath } from "./hand.ts";
import { inEurope, inItaly, kmBetween, mercatorToLonLat, project, simplify, unproject, WIDTH } from "./geo.ts";

describe("the map's projection", () => {
  it("is the one the map is drawn in (places/ground.ts, and so scripts/map/export.ts)", () => {
    for (const [lon, lat] of [[12.5, 41.9], [-5.98, 37.39], [1.08, 51.28], [13.37, 45.77], [-0.58, 44.84]] as const) {
      expect(project(lon, lat)).toEqual(placesProject(lon, lat));
      const [x, y] = project(lon, lat);
      expect(unproject(x, y)).toEqual(placesUnproject(x, y));
    }
  });

  it("puts Rome, Genoa and London where the map does", () => {
    expect(project(12.5, 41.9)[0]).toBeCloseTo(4380.4, 0);
    expect(project(8.93, 44.41)[1]).toBeCloseTo(1527.35, 0);
    expect(project(1.08, 51.28)[1]).toBeCloseTo(1328.04, 0);
    expect(unproject(...project(9.69, 45.05))[0]).toBeCloseTo(9.69, 9);
  });

  it("reads Itiner-e's World Mercator back to lon/lat on the ellipsoid, not the sphere", () => {
    // Itiner-e's first point of Ariminum-Placentia is 1398988.28, 5445100.70: Rimini, 12.57, 44.06.
    // The spherical inverse would put it 20 km south, at 43.87.
    const [lon, lat] = mercatorToLonLat(1398988.2767, 5445100.6993);
    expect(lon).toBeCloseTo(12.57, 2);
    expect(lat).toBeCloseTo(44.06, 2);
    // Tangier's first point in the source, -646792.23, 4246439.39
    const [tlon, tlat] = mercatorToLonLat(-646792.2346100062, 4246439.386736222);
    expect(tlon).toBeCloseTo(-5.81, 1);
    expect(tlat).toBeCloseTo(35.79, 1);
    expect(kmBetween([12.57, 43.87], [11.34, 44.49])).toBeCloseTo(120, 0);
  });
});

describe("simplifying a line to the map's grid", () => {
  it("keeps the ends and drops points on a straight run", () => {
    const line = Array.from({ length: 100 }, (_, i): [number, number] => [i, i * 0.5]);
    expect(simplify(line, TOLERANCE)).toEqual([line[0], line[99]]);
  });

  it("keeps a bend that leaves the line by more than the tolerance", () => {
    const line: [number, number][] = [[0, 0], [1, 1], [2, 0]];
    expect(simplify(line, TOLERANCE)).toEqual(line);
    expect(simplify([[0, 0], [1, 0.1], [2, 0]], TOLERANCE)).toEqual([[0, 0], [2, 0]]);
  });
});

describe("Europe and Italy", () => {
  it("holds the continent's roads, eastern Thrace and Constantinople, and leaves Africa's and Anatolia's out", () => {
    expect(inEurope([12.5, 41.9])).toBe(true); // Rome
    expect(inEurope([8.93, 44.41])).toBe(true); // Genoa
    expect(inEurope([-0.58, 44.84])).toBe(true); // Bordeaux
    expect(inEurope([1.25, 41.12])).toBe(true); // Tarragona
    expect(inEurope([-6.29, 36.53])).toBe(true); // Cádiz
    expect(inEurope([28.98, 41.01])).toBe(true); // Constantinople
    expect(inEurope([28.13, 41.07])).toBe(true); // Selymbria
    expect(inEurope([24.03, 49.84])).toBe(true); // Lviv
    expect(inEurope([-5.0, 34.0])).toBe(false); // Morocco
    expect(inEurope([32.0, 39.0])).toBe(false); // Anatolia
    expect(inEurope([23.7, 37.9])).toBe(true); // Athens, by the Peloponnese's box
    expect(inItaly([12.5, 41.9])).toBe(true);
    expect(inItaly([9.11, 39.22])).toBe(true); // Sardinia
    expect(inItaly([9.15, 42.15])).toBe(false); // Corsica, Genoa's but not Italy
  });
});

describe("the roads file", () => {
  it("writes and reads exactly, named roads, a 64-bit mask and hand stretches and all", () => {
    const roads: Roads = {
      named: ["Via Aemilia", "Via Appia"],
      roads: [
        { name: "Ariminum-Placentia", kind: "main", certainty: "conjectured", named: 1n, parts: [[[1.25, 2.5], [3, 4]]] },
        { name: "Tarracinae-Rome", kind: "main", certainty: "certain", named: 2n, parts: [[[5, 6]], [[7, 8], [9, 10]]] },
        { name: "A via (hand)", kind: "main", certainty: "hand", named: 1n << 40n, parts: [[[11, 12], [13, 14]]] },
        { name: "A via", kind: "secondary", certainty: "hypothetical", named: 0n, parts: [] },
      ],
    };
    expect(decode(encode(roads))).toEqual(roads);
    expect(encode(roads).subarray(0, 4).toString("ascii")).toBe(MAGIC);
    expect(encode(decode(encode(roads)))).toEqual(encode(roads));
  });

  it("is built, in the map's pixels, with the hand file's named roads", () => {
    const roads = decode(zstdDecompressSync(readFileSync(OUT)));
    const hand = JSON.parse(readFileSync(HAND, "utf8")) as { roads: { name: string; segments: string[]; hand?: unknown[] }[] };
    expect(roads.named).toEqual(hand.roads.map((r) => r.name));
    expect(roads.named.length).toBeGreaterThanOrEqual(32);
    expect(roads.roads.length).toBeGreaterThan(4000);
    for (const road of roads.roads) {
      for (const part of road.parts) {
        for (const [x, y] of part) {
          expect(x).toBeGreaterThanOrEqual(0);
          expect(x).toBeLessThanOrEqual(WIDTH);
          expect(y).toBeGreaterThanOrEqual(0);
          expect(y).toBeLessThanOrEqual(4096);
        }
      }
    }
    // Every named road has geometry in the file: Itiner-e's stretches, a hand course, or both.
    for (let i = 0; i < roads.named.length; i++) {
      const inFile = roads.roads.filter((r) => namedHas(r.named, i)).length;
      expect(inFile, roads.named[i]).toBeGreaterThan(0);
    }
    // The medieval routes have hand geometry of their own; the Francigena is no longer empty.
    const francigena = roads.roads.filter((r) => r.name.startsWith("Via Francigena ("));
    expect(francigena.length).toBeGreaterThan(0);
    for (const road of francigena) expect(road.certainty).toBe("hand");
  });

  it("is what its sources give, and the same every time", { timeout: 180000 }, () => {
    if (!existsSync(RAW)) return; // the source is downloaded on the build server only
    const out = execFileSync("node", ["--max-old-space-size=8192", fileURLToPath(new URL("./build.ts", import.meta.url)), "--check"], { encoding: "utf8" });
    expect(out).toContain("up to date");
  });
});

describe("the hand-kept roads of 1490", () => {
  const hand = JSON.parse(readFileSync(HAND, "utf8")) as {
    roads: {
      name: string;
      kind: string;
      inUse1490: boolean;
      course: { town: string; at: [number, number] }[];
      segments: string[];
      hand?: { label: string; via: string[]; water?: boolean }[];
      source: string;
      reuses?: string[];
    }[];
  };

  it("names the roads the task asks about, each with its course and source", () => {
    const names = hand.roads.map((r) => r.name);
    for (const name of [
      "Via Aemilia", "Via Postumia", "Via Francigena", "Via Cassia", "Via Flaminia", "Via Aurelia",
      "Via Salaria", "Via Tiburtina Valeria", "Via Latina", "Via Popilia", "Via Annia", "Via Claudia Augusta",
      "Via Julia Augusta", "Via Egnatia", "Via Militaris", "Via Agrippa (Rhone)", "Via Agrippa (Rhine)",
      "Via Belgica", "Brenner road", "Reschen road", "Mont Cenis road", "Great St Bernard road", "Gotthard road",
      "Camino Frances", "Via Regia", "Amber Road", "Flanders-Champagne-Italy road",
    ]) expect(names).toContain(name);
    for (const road of hand.roads) {
      expect(road.source.length, road.name).toBeGreaterThan(40);
      expect(road.course.length, road.name).toBeGreaterThan(1);
      expect(road.inUse1490, road.name).toBe(true);
      for (const p of road.course) expect(inEurope(p.at), `${road.name}: ${p.town}`).toBe(true);
    }
  });

  it("gives the Francigena its own course, and keeps it a medieval road", () => {
    const francigena = hand.roads.find((r) => r.name === "Via Francigena")!;
    expect(francigena.kind).toBe("medieval");
    expect(francigena.segments).toEqual([]);
    expect(francigena.hand!.length).toBeGreaterThan(0);
    expect(francigena.hand!.some((h) => h.water)).toBe(true);
    expect(francigena.reuses).toEqual(["Via Aurelia", "Via Cassia", "Via Appia"]);
  });

  it("draws every hand course between towns of the road's own course", () => {
    for (const road of hand.roads) {
      const towns = new Set(road.course.map((p) => p.town));
      const labels = new Set<string>();
      for (const leg of road.hand ?? []) {
        expect(labels.has(leg.label), `${road.name}: ${leg.label}`).toBe(false);
        labels.add(leg.label);
        expect(leg.via.length, `${road.name}: ${leg.label}`).toBeGreaterThanOrEqual(2);
        for (const town of leg.via) expect(towns.has(town), `${road.name}: ${town}`).toBe(true);
        if (leg.water) expect(leg.via.length, `${road.name}: ${leg.label}`).toBe(2);
      }
    }
  });

  it("draws a ferry straight and a land course through the map's pixels", () => {
    const ferry = handPath([[1.08, 51.28], [1.86, 50.95]], true);
    expect(ferry).toEqual([project(1.08, 51.28), project(1.86, 50.95)]);
  });

  it("names no stretch Itiner-e lacks, and no stretch twice", { timeout: 120000 }, () => {
    if (!existsSync(RAW)) return;
    const names = new Set((JSON.parse(readFileSync(RAW, "utf8")) as { features: { properties: { Name?: string } }[] }).features.map((f) => f.properties.Name));
    for (const road of hand.roads) {
      expect(new Set(road.segments).size, road.name).toBe(road.segments.length);
      for (const segment of road.segments) expect(names.has(segment), `${road.name}: ${segment}`).toBe(true);
    }
  });
});
