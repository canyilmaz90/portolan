import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { zstdDecompressSync } from "node:zlib";
import { beforeAll, describe, expect, it } from "vitest";
import { loadContent } from "../content/load.ts";
import { ROOT } from "../map/paths.ts";
import { HAND, LIMITS, OUT } from "./build.ts";
import { decode, EVIDENCE, encode, type FileCounty, TOWN, VILLAGE, WALLS_UNKNOWN } from "./format.ts";
import { type Ground, loadGround, MAP_DIR, project } from "./ground.ts";
import { ITALY, inRegion } from "./region.ts";
import {
  built, type Candidate, choose, COUNTRY_LEAST, counts, gap, hasTownEvidence, junk, normal, rank, Spacing,
  type Settled, seatPeople, TOWN_GAP, townPeople, townRank, UNIT, VILLAGE_GAP, villagePeople, WIDEST_GAP,
} from "./rules.ts";
import { RAW } from "./sources.ts";

describe("the evidence and density rules", () => {
  it("gives a plain county of Pavia's size its villages and countryside people", () => {
    // Pavia: 93,600 people on plain, the seat 16,000 (Buringh). Towns come from historical evidence, never area.
    const n = counts(93600, seatPeople(93600, 16000), "plains");
    expect(n.villages).toBe(120); // floor(0.7 x 77,600 / 450)
    expect(n.townPeople).toBeCloseTo(19400);
  });

  it("scales villages to the people outside the seat on mountainous land", () => {
    const n = counts(10000, seatPeople(10000, undefined), "mountains");
    expect(seatPeople(10000, undefined)).toBe(1800);
    expect(n.villages).toBe(Math.floor((0.7 * 8200) / 220));
  });

  it("caps the seat's share without Buringh, and keeps a countryside about a city bigger than its county", () => {
    expect(seatPeople(200000, undefined)).toBe(8000);
    expect(seatPeople(200000, 55000)).toBe(55000);
    const genoa = counts(55700, 58000, "mountains");
    expect(genoa.villages).toBe(Math.floor((0.7 * COUNTRY_LEAST * 55700) / 220));
  });

  it("shares the towns' people by rank, keeping the sourced ones", () => {
    const pops = townPeople([7000, 0, 0, 0], 13000);
    expect(pops[0]).toBe(7000);
    expect(pops[1]!).toBeGreaterThan(pops[2]!);
    expect(pops[2]!).toBeGreaterThan(pops[3]!);
    for (const p of pops.slice(1)) expect(p).toBeLessThanOrEqual(4000);
    expect(townPeople([0, 0], 100)).toEqual([1000, 1000]);
    const villages = villagePeople([1, 2, 3], 1500, "hills");
    expect(villages.reduce((a, b) => a + b, 0)).toBeCloseTo(1500, -1);
  });

  it("requires historical evidence for towns and never promotes a bare modern comune", () => {
    const ev = (e: Partial<Parameters<typeof townRank>[0]>) => ({ buringh: 0, see: false, commune: false, modern: 0, ...e });
    expect(hasTownEvidence(ev({ buringh: 2000 }))).toBe(true);
    expect(hasTownEvidence(ev({ see: true }))).toBe(true);
    expect(hasTownEvidence(ev({ hand: "town" }))).toBe(true);
    expect(hasTownEvidence(ev({ commune: true, modern: 120000 }))).toBe(false);
    expect(townRank(ev({ commune: true, modern: 120000 }))).toBe(-Infinity);
    expect(townRank(ev({ modern: 50000 }))).toBe(-Infinity);
    expect(townRank(ev({ hand: "village", buringh: 5000 }))).toBe(-Infinity);
    expect(townRank(ev({ buringh: 2000, modern: 3000 }))).toBeGreaterThan(townRank(ev({ see: true, commune: true, modern: 1200 })));
  });
});

describe("names", () => {
  it("drops huts, stations, beaches, quarters and farms", () => {
    for (const n of ["Rifugio Cantore", "Stazione di Voghera", "Lido di Camaiore", "Marina di Pisa", "Etruria (historical region)", "Località Produttiva", "Cascina Bianca", "Soverato Marina"]) {
      expect(junk(n, false), n).toBe(true);
    }
    for (const n of ["Santa Marina", "Casale Monferrato", "Pavia", "Villa Santina"]) expect(junk(n, true), n).toBe(false);
    expect(junk("Casalbordino-Miracoli", false)).toBe(true);
    expect(junk("Saint-Florent", false, "FR")).toBe(false);
  });

  it("matches names whatever their accents and spelling", () => {
    expect(normal("Colle di Val d'Elsa")).toBe("colle di val d elsa");
    expect(normal("S. Gimignano")).toBe("san gimignano");
    expect(normal("Châtillon")).toBe("chatillon");
  });
});

describe("the spacing, chosen", () => {
  const cand = (key: string, x: number, y: number, buringh = 2000): Candidate => ({ key, x, y, evidence: { buringh, see: false, commune: true, modern: 1000 } });

  it("keeps two towns' drawn edges from touching and lets the better one stand", () => {
    const settled = new Spacing<Settled>(5);
    const near = (2 * built(2000) + TOWN_GAP) * UNIT * 0.9;
    const out = choose([cand("a", 0, 0, 2000), cand("b", near, 0, 3000), cand("c", 10, 0, 2000)], (c) => townRank(c.evidence), () => 5, () => "", "town", () => 2000, settled);
    expect(out.map((c) => c.key)).toEqual(["b", "c"]);
  });

  it("gives the same choice whatever order the candidates come in", () => {
    const cands = Array.from({ length: 60 }, (_, i) => cand(String(i).padStart(3, "0"), (i * 7.3) % 13, (i * 3.1) % 11, 0));
    const run = (list: Candidate[]) =>
      choose(list, (c) => rank(c.evidence), () => 20, () => "", "village", () => 0, new Spacing<Settled>(5)).map((c) => c.key);
    const shuffled = [...cands].sort((a, b) => ((a.x * 31 + a.y) % 7) - ((b.x * 31 + b.y) % 7));
    expect(run(shuffled)).toEqual(run(cands));
  });

  it("writes and reads the file exactly", () => {
    const counties: FileCounty[] = [
      { number: 7, seatPop: 16000, places: [{ x: 1.5, y: 2.25, pop: 3000, county: 7, kind: TOWN, evidence: 9, walls: 2, name: "Mortara" }] },
      { number: 9, seatPop: 4000, places: [{ x: 3, y: 4, pop: 300, county: 9, kind: VILLAGE, evidence: 8, walls: WALLS_UNKNOWN, name: "" }] },
    ];
    expect(decode(encode(counties))).toEqual(counties);
    expect(encode(counties)).toEqual(encode(decode(encode(counties))));
  });
});

describe("the places of 1490 as built", () => {
  const counties = decode(zstdDecompressSync(readFileSync(OUT)));
  const places = counties.flatMap((c) => c.places);
  const content = loadContent();
  const table = JSON.parse(readFileSync(join(MAP_DIR, "counties.json"), "utf8")) as { counties: { id: string }[] };
  const hand = JSON.parse(readFileSync(HAND, "utf8")) as {
    later: { name: string; at?: [number, number]; county?: string }[];
  };
  let ground: Ground;
  beforeAll(async () => {
    const xs = ITALY.flat().map((p) => project(p[0], p[1]));
    const box = { x0: Math.floor(Math.min(...xs.map((p) => p[0]))) - 8, y0: Math.floor(Math.min(...xs.map((p) => p[1]))) - 8, x1: Math.ceil(Math.max(...xs.map((p) => p[0]))) + 8, y1: Math.ceil(Math.max(...xs.map((p) => p[1]))) + 8 };
    ground = await loadGround(box);
  }, 60000);

  it("covers every county whose seat is built as a town, and only those", () => {
    const ids = counties.map((c) => table.counties[c.number - 1]!.id).sort();
    expect(ids).toEqual(content.countyIds.filter((id) => inRegion(content.counties[id]!.seat)).sort());
    const towns = places.filter((p) => p.kind === TOWN);
    expect(towns.length).toBeGreaterThan(350);
    expect(places.filter((p) => p.kind === VILLAGE).length).toBeGreaterThan(5000);
    // Every town must rest on historical evidence of 1490 (Buringh, a see, or a hand-attested town), never a bare comune.
    const historical = EVIDENCE.buringh | EVIDENCE.see | EVIDENCE.hand;
    for (const t of towns) {
      expect(t.evidence & historical, t.name).not.toBe(0);
      expect(t.walls <= 3 || t.walls === WALLS_UNKNOWN, `${t.name} walls=${t.walls}`).toBe(true);
    }
    expect(towns.filter((t) => t.walls <= 3).length).toBeGreaterThan(200);
  });

  it("puts every place inside its county and on land", () => {
    for (const p of places) {
      expect(ground.county(p.x, p.y), `${p.name || "a village"} at ${p.x},${p.y}`).toBe(p.county);
      expect(ground.shore(p.x, p.y)).toBeGreaterThanOrEqual(LIMITS.shore - 1e-3);
    }
  });

  it("keeps the gaps: drawn towns never touch, villages stand apart", () => {
    const settled: (Settled & { name: string })[] = [
      ...counties.map((c) => {
        const id = table.counties[c.number - 1]!.id;
        const [x, y] = project(...content.counties[id]!.seat);
        return { x, y, kind: "seat" as const, pop: c.seatPop, name: id };
      }),
      ...places.map((p) => ({ x: p.x, y: p.y, kind: p.kind === TOWN ? ("town" as const) : ("village" as const), pop: p.kind === TOWN ? Math.min(p.pop, 12000) : 0, name: p.name })),
    ];
    const grid = new Spacing<Settled & { name: string }>(4);
    const clashes: string[] = [];
    for (const s of settled) {
      if (s.kind !== "seat") {
        grid.clash(s.x, s.y, WIDEST_GAP, (o, d) => {
          // A seat's own spot is the content's; places keep their gaps from it as from each other.
          const ok = d >= gap(s, o) - 1e-4;
          if (!ok) clashes.push(`${s.name || "village"} - ${o.name || "village"} ${d.toFixed(2)}`);
          return true;
        });
      }
      grid.add(s);
    }
    expect(clashes).toEqual([]);
    expect(VILLAGE_GAP * UNIT).toBeCloseTo(0.888);
  });

  it("leaves out the places founded after 1490", () => {
    const towns = places.filter((p) => p.kind === TOWN);
    for (const l of hand.later) {
      expect(towns.map((t) => normal(t.name))).not.toContain(normal(l.name));
      if (l.at) {
        // No village where it stands either (within half a kilometre of the point the hand file gives).
        const [x, y] = project(...l.at);
        expect(places.filter((p) => p.kind === VILLAGE && Math.hypot(p.x - x, p.y - y) < 0.15).length, l.name).toBe(0);
      }
    }
  });

  it("is what its sources give, and the same every time", { timeout: 120000 }, () => {
    if (!existsSync(join(RAW, "geonames-IT", "IT.txt"))) return; // the sources are downloaded on the build server only
    const out = execFileSync("node", ["--max-old-space-size=8192", join(ROOT, "scripts/places/build.ts"), "--check"], { encoding: "utf8" });
    expect(out).toContain("up to date");
  });
});

describe("the region", () => {
  it("is godot/map/settlements.gd's ITALY", () => {
    const gd = readFileSync(join(ROOT, "godot/map/settlements.gd"), "utf8");
    const block = gd.slice(gd.indexOf("const ITALY := ["), gd.indexOf("]\nconst LEFT_OUT"));
    const shapes = block.split(/\],\s*\[/).map((s) => [...s.matchAll(/Vector2\(([-\d.]+), ([-\d.]+)\)/g)].map((m) => [Number(m[1]), Number(m[2])]));
    expect(shapes).toEqual(ITALY);
  });
});
