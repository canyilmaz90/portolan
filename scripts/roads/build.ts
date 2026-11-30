// The great roads of 1490, as data for the map's road net: Itiner-e's Roman roads in Europe, grouped by their own
// name, rank and certainty, simplified to the map's resolution, in the map's own pixels.
//
//   npm run roads:download        Itiner-e's GeoJSON into data/raw/roads/ (gitignored)
//   npm run roads:build           godot/data/map/roads.bin.zst, its credits, and build/roads/report.json
//   npm run roads:build -- --check   whether the committed file is what the source and the hand file give
//
// Reads Itiner-e (Zenodo 17122148, CC BY 4.0; stable, checksummed in data/roads/sources.json) and the hand-kept
// decisions of data/map/roads-1490.json: which of its roads were the great roads still in use in 1490, their names,
// their courses by towns, and the source for each. Writes:
//   godot/data/map/roads.bin.zst       the compact file (format.ts), committed; no drawing reads it yet
//   godot/data/map/ROADS-CREDITS.md    the source's credit, committed
//   build/roads/report.json            the numbers and each named road's stretches, for review (gitignored)
//
// Itiner-e is in EPSG:3395 (World Mercator, metres); the map is Miller cylindrical, 8192 x 4096, as
// scripts/map/export.ts writes it. Only roads with a point in Europe are kept, so North Africa's and Anatolia's
// roads stay out; a road whose line crosses Europe's edge is kept whole.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { zstdCompressSync, zstdDecompressSync } from "node:zlib";
import { ROOT } from "../map/paths.ts";
import { encode, namedHas, namedSet, type Certainty, type Kind, type Road, type Roads } from "./format.ts";
import { handPath } from "./hand.ts";
import {
  inEurope, inItaly, kmBetween, mercatorToLonLat, project, simplify, unproject,
} from "./geo.ts";

export const SOURCES = join(ROOT, "data/roads/sources.json");
export const HAND = join(ROOT, "data/map/roads-1490.json");
export const RAW = join(ROOT, "data/raw/roads/itinere_roads.geojson");
export const OUT = join(ROOT, "godot/data/map/roads.bin.zst");
export const CREDITS = join(ROOT, "godot/data/map/ROADS-CREDITS.md");
export const REPORT = join(ROOT, "build/roads/report.json");

/** A quarter of a map pixel: the map's own grid is one, and the source's points are finer than it needs. */
export const TOLERANCE = 0.25;

interface Feature {
  properties: {
    Name?: string;
    Type?: string;
    Route_Type?: number;
    Segment_s?: string;
    Shape_Leng?: number;
  };
  geometry: { type: string; coordinates: number[][] | number[][][] };
}

interface CoursePoint {
  town: string;
  latin?: string;
  at: [number, number];
}
/** A stretch the source lacks, drawn by hand between named towns of the road's course (scripts/roads/hand.ts). */
interface HandCourse {
  label: string;
  via: string[];
  /** A ferry: a straight line over water (Canterbury-Calais). */
  water?: boolean;
  note?: string;
}
interface NamedRoad {
  name: string;
  also?: string[];
  kind: string;
  inUse1490: boolean;
  course: CoursePoint[];
  segments: string[];
  hand?: HandCourse[];
  reuses?: string[];
  source: string;
  note?: string;
}
interface Hand {
  note: string;
  roads: NamedRoad[];
}

interface Counts {
  roads: number;
  features: number;
  points: number;
  km: number;
  main: number;
  secondary: number;
  certain: number;
  conjectured: number;
  hypothetical: number;
  hand: number;
}
interface NamedReport {
  name: string;
  kind: string;
  inUse1490: boolean;
  course: string[];
  segments: string[];
  foundSegments: string[];
  missingSegments: string[];
  hand: string[];
  handKm: number;
  foundKm: number;
  found: boolean;
  roads: number;
  km: number;
  source: string;
  note?: string;
}
interface Report {
  source: string;
  europe: Counts;
  italy: Counts;
  named: NamedReport[];
  totals: { named: number; foundKm: number; handKm: number; handStretches: number };
  sample: { name: string; named: string[]; kind: Kind; certainty: Certainty; km: number; from: [number, number]; to: [number, number] }[];
}

const empty = (): Counts => ({
  roads: 0, features: 0, points: 0, km: 0, main: 0, secondary: 0, certain: 0, conjectured: 0, hypothetical: 0, hand: 0,
});

const kindOf = (type: string | undefined): Kind | undefined => {
  if (type === "Main Road") return "main";
  if (type === "Secondary Road") return "secondary";
  return undefined;
};
const certaintyOf = (s: string | undefined): Certainty | undefined => {
  if (s === "Certain") return "certain";
  if (s === "Conjectured") return "conjectured";
  if (s === "Hypothetical") return "hypothetical";
  return undefined;
};

/** Every point of a feature's line(s), in the source's metres. */
const partsOf = (feature: Feature): number[][][] =>
  feature.geometry.type === "LineString" ? [feature.geometry.coordinates as number[][]] : (feature.geometry.coordinates as number[][][]);

function count(c: Counts, road: Road, km: number, features: number): void {
  c.roads += 1;
  c.features += features;
  c.km += km;
  c[road.certainty] += 1;
  if (road.kind === "main") c.main += 1;
  else c.secondary += 1;
  for (const part of road.parts) c.points += part.length;
}

async function main(): Promise<void> {
  const hand = JSON.parse(readFileSync(HAND, "utf8")) as Hand;
  const source = (JSON.parse(readFileSync(SOURCES, "utf8")) as { name: string; title: string; page: string; authors?: string; license: string; use: string; version?: string }[])[0]!;
  if (!existsSync(RAW)) throw new Error(`no ${RAW}: run npm run roads:download first`);
  const geo = JSON.parse(readFileSync(RAW, "utf8")) as { features: Feature[] };

  // Itiner-e's features in Europe, grouped by the name, rank and certainty they give (one group is one road, its
  // parts the stretches the source split it into).
  interface Group {
    name: string;
    kind: Kind;
    certainty: Certainty;
    features: number;
    parts: [number, number][][];
    keys: Set<string>;
    km: number;
  }
  const groups = new Map<string, Group>();
  let features = 0;
  for (const feature of geo.features) {
    const name = feature.properties.Name;
    const kind = kindOf(feature.properties.Type);
    const certainty = certaintyOf(feature.properties.Segment_s);
    if (!name || !kind || !certainty) continue;
    const parts: [number, number][][] = [];
    let europe = false;
    for (const part of partsOf(feature)) {
      const lonLat = part.map(([x, y]) => mercatorToLonLat(x!, y!));
      if (lonLat.some(inEurope)) europe = true;
      parts.push(lonLat.map(([lon, lat]) => project(lon, lat)));
    }
    if (!europe) continue;
    features += 1;
    const key = `${name}\u0000${kind}\u0000${certainty}`;
    let group = groups.get(key);
    if (!group) {
      group = { name, kind, certainty, features: 0, parts: [], keys: new Set(), km: 0 };
      groups.set(key, group);
    }
    group.features += 1;
    for (const part of parts) {
      const simple = simplify(part, TOLERANCE);
      // The same stretch appears twice in the source in a few places (different bibliographies): keep one.
      const k = simple.map(([x, y]) => `${Math.round(x * 8)},${Math.round(y * 8)}`).join(";");
      if (group.keys.has(k)) continue;
      group.keys.add(k);
      group.parts.push(simple);
      for (let i = 1; i < simple.length; i++) {
        group.km += kmBetween(unproject(...simple[i - 1]!), unproject(...simple[i]!));
      }
    }
  }

  // The hand file's names, matched to Itiner-e's stretches by their names. A stretch may belong to more than one
  // named road (the Appia and the Francigena share the road south of Rome), so each road carries a bit mask.
  const named = hand.roads.map((r) => r.name);
  if (named.length > 64) throw new Error(`${named.length} named roads: the format holds 64`);
  const byName = new Map<string, Group[]>();
  for (const group of groups.values()) {
    const list = byName.get(group.name) ?? [];
    list.push(group);
    byName.set(group.name, list);
  }
  const mask = new Map<Group, bigint>();
  const namedReports: NamedReport[] = [];
  const handRoads: Road[] = [];
  for (let i = 0; i < hand.roads.length; i++) {
    const road = hand.roads[i]!;
    const found: string[] = [];
    const missing: string[] = [];
    const chosen = new Set<Group>();
    for (const segment of road.segments) {
      const list = byName.get(segment);
      if (!list) {
        missing.push(segment);
        continue;
      }
      found.push(segment);
      for (const group of list) {
        chosen.add(group);
        mask.set(group, namedSet(mask.get(group) ?? 0n, i));
      }
    }
    let km = 0;
    for (const group of chosen) km += group.km;

    // The courses no source has: the towns of the road's own course, joined over the land (hand.ts). A ferry is a
    // straight line over the water. Each becomes one more stretch in the file, marked `hand`.
    const at = new Map(road.course.map((p) => [p.town, p.at]));
    const handLabels: string[] = [];
    let handKm = 0;
    for (const leg of road.hand ?? []) {
      const via = leg.via.map((town) => {
        const point = at.get(town);
        if (!point) throw new Error(`${road.name}: the hand course names ${town}, which is not in its course`);
        return point;
      });
      const path = handPath(via, leg.water);
      let legKm = 0;
      for (let k = 1; k < path.length; k++) legKm += kmBetween(unproject(...path[k - 1]!), unproject(...path[k]!));
      handLabels.push(leg.label);
      handKm += legKm;
      handRoads.push({
        name: `${road.name} (${leg.label})`,
        kind: "main",
        certainty: "hand",
        named: namedSet(0n, i),
        parts: [path],
      });
    }

    namedReports.push({
      name: road.name,
      kind: road.kind,
      inUse1490: road.inUse1490,
      course: road.course.map((p) => p.town),
      segments: road.segments,
      foundSegments: found,
      missingSegments: missing,
      hand: handLabels,
      handKm: Math.round(handKm),
      foundKm: Math.round(km),
      // A medieval road (the Francigena) has no Roman stretches of its own: its hand course is its geometry.
      found: road.segments.length === 0 ? handLabels.length > 0 : missing.length === 0,
      roads: chosen.size,
      km: Math.round(km + handKm),
      source: road.source,
      ...(road.note ? { note: road.note } : {}),
    });
  }

  // The file: Itiner-e's groups and the hand courses in a stable order, the named roads' order as the hand file has it.
  const sorted = [...groups.values()].sort((a, b) =>
    a.name.localeCompare(b.name, "en") || a.kind.localeCompare(b.kind) || a.certainty.localeCompare(b.certainty));
  const roads: Road[] = [
    ...sorted.map((g) => ({ name: g.name, kind: g.kind, certainty: g.certainty, named: mask.get(g) ?? 0n, parts: g.parts })),
    ...handRoads,
  ].sort((a, b) => a.name.localeCompare(b.name, "en") || a.certainty.localeCompare(b.certainty));
  const file: Roads = { named, roads };
  const bin = encode(file);

  if (process.argv.includes("--check")) {
    const same = existsSync(OUT) && Buffer.compare(zstdDecompressSync(readFileSync(OUT)), bin) === 0;
    console.log(same ? "roads.bin.zst is up to date" : "roads.bin.zst is out of date: run npm run roads:build");
    process.exit(same ? 0 : 1);
  }

  // The numbers: Europe, Italy, and each named road's stretches.
  const europe = empty();
  const italy = empty();
  for (const g of sorted) {
    const road: Road = { name: g.name, kind: g.kind, certainty: g.certainty, named: 0n, parts: g.parts };
    count(europe, road, g.km, g.features);
    const touchesItaly = g.parts.some((part) => part.some(([x, y]) => inItaly(unproject(x, y))));
    if (touchesItaly) count(italy, road, g.km, g.features);
  }
  for (const road of handRoads) {
    let km = 0;
    for (const part of road.parts) for (let i = 1; i < part.length; i++) km += kmBetween(unproject(...part[i - 1]!), unproject(...part[i]!));
    count(europe, road, km, 0);
    if (road.parts.some((part) => part.some(([x, y]) => inItaly(unproject(x, y))))) count(italy, road, km, 0);
  }
  const sample = (() => {
    const touchItaly = (g: Group) => g.parts.some((part) => part.some(([x, y]) => inItaly(unproject(x, y))));
    const namedOf = (g: Group) => named.filter((_, i) => namedHas(mask.get(g) ?? 0n, i));
    const ends = (g: Group) => {
      // The two ends of the group's whole extent: the map's x if it runs east-west, else its y.
      const points = g.parts.flat();
      const xs = points.map(([x]) => x);
      const ys = points.map(([, y]) => y);
      const across = Math.max(...xs) - Math.min(...xs) >= Math.max(...ys) - Math.min(...ys);
      const at = (sign: 1 | -1) =>
        points.reduce((best, p) => ((sign > 0 ? p[across ? 0 : 1] > best[across ? 0 : 1] : p[across ? 0 : 1] < best[across ? 0 : 1]) ? p : best), points[0]!);
      const round = (p: [number, number]): [number, number] => unproject(...p).map((v) => Math.round(v * 100) / 100) as [number, number];
      return { from: round(at(-1)), to: round(at(1)) };
    };
    // One group for each named road (the largest, so a road shows its longest stretch), then the largest roads that
    // are not named: a sample of what the file holds.
    const best = new Map<number, Group>();
    for (const g of sorted) {
      if (!touchItaly(g)) continue;
      for (let i = 0; i < named.length; i++) {
        if (!namedHas(mask.get(g) ?? 0n, i)) continue;
        const have = best.get(i);
        if (!have || g.km > have.km) best.set(i, g);
      }
    }
    const great = [...best.entries()].sort((a, b) => b[1].km - a[1].km).slice(0, 6).map(([, g]) => g);
    const other = sorted.filter((g) => touchItaly(g) && (mask.get(g) ?? 0n) === 0n).sort((a, b) => b.km - a.km).slice(0, 2);
    return [...great, ...other].map((g) => ({
      name: g.name,
      named: namedOf(g),
      kind: g.kind,
      certainty: g.certainty,
      km: Math.round(g.km),
      ...ends(g),
    }));
  })();
  const report: Report = {
    source: `${source.title} (${source.authors}), ${source.version}, ${source.license}: ${source.page}`,
    europe,
    italy,
    named: namedReports,
    totals: {
      named: namedReports.length,
      foundKm: namedReports.reduce((sum, r) => sum + r.foundKm, 0),
      handKm: namedReports.reduce((sum, r) => sum + r.handKm, 0),
      handStretches: namedReports.reduce((sum, r) => sum + r.hand.length, 0),
    },
    sample,
  };

  writeFileSync(OUT, zstdCompressSync(bin));
  mkdirSync(join(ROOT, "build/roads"), { recursive: true });
  writeFileSync(REPORT, JSON.stringify(report, null, 1));
  writeFileSync(join(ROOT, "build/roads/named-roads.geojson"), namedGeoJson(file, namedReports));
  writeCredits(source);

  console.log(
    `roads: ${europe.roads} roads in Europe, ${europe.points} points, ${europe.km.toFixed(0)} km ` +
      `(${europe.main} main, ${europe.secondary} secondary; ${europe.certain} certain, ${europe.conjectured} conjectured, ` +
      `${europe.hypothetical} hypothetical, ${europe.hand} hand-drawn); ${(bin.length / 1e3).toFixed(0)} kB, ` +
      `${(zstdCompressSync(bin).length / 1e3).toFixed(0)} kB zstd`,
  );
  console.log(`Italy: ${italy.roads} roads touching it, ${italy.km.toFixed(0)} km`);
  console.log(
    `named roads: ${report.totals.named}, ${report.totals.foundKm} km in Itiner-e stretches, ` +
      `${report.totals.handKm} km hand-drawn in ${report.totals.handStretches} stretches`,
  );
  for (const r of namedReports) {
    const state = !r.found
      ? `partly found (${r.missingSegments.length} missing)`
      : r.segments.length === 0
        ? "hand-drawn"
        : r.hand.length > 0
          ? "found, with hand-drawn gaps"
          : "found";
    console.log(`  ${r.name}: ${state}, ${r.foundSegments.length}/${r.segments.length} stretches, ${r.km} km (${r.foundKm} found + ${r.handKm} hand)`);
    if (r.missingSegments.length > 0) console.log(`    missing: ${r.missingSegments.join(", ")}`);
    if (r.hand.length > 0) console.log(`    hand: ${r.hand.join(", ")}`);
  }
  for (const s of sample) console.log(`  sample: ${s.name}${s.named.length ? ` [${s.named.join(", ")}]` : ""} (${s.kind}, ${s.certainty}) ${s.km} km ${s.from.join(",")} -> ${s.to.join(",")}`);
}

const LICENSES: Record<string, string> = {
  "CC BY 4.0": "https://creativecommons.org/licenses/by/4.0/",
  CC0: "https://creativecommons.org/publicdomain/zero/1.0/",
};

/** The named roads' geometry in lon/lat, for looking at the courses on any map (build/roads/named-roads.geojson). */
function namedGeoJson(roads: Roads, report: NamedReport[]): string {
  const features = [];
  for (let i = 0; i < roads.named.length; i++) {
    for (const road of roads.roads) {
      if (!namedHas(road.named, i)) continue;
      for (const part of road.parts) {
        if (part.length < 2) continue;
        features.push({
          type: "Feature",
          properties: {
            road: roads.named[i],
            segment: road.name,
            kind: road.kind,
            certainty: road.certainty,
            inUse1490: report[i]?.inUse1490 ?? true,
          },
          geometry: { type: "LineString", coordinates: part.map(([x, y]) => unproject(x, y).map((v) => Math.round(v * 1e5) / 1e5)) },
        });
      }
    }
  }
  return JSON.stringify({ type: "FeatureCollection", features });
}

/** godot/data/map/ROADS-CREDITS.md: Itiner-e's CC BY 4.0 asks for the credit, and says how the file was made. */
function writeCredits(source: { title: string; page: string; authors?: string; version?: string; license: string; use: string }): void {
  const licence = LICENSES[source.license] ? `[${source.license}](${LICENSES[source.license]})` : source.license;
  const lines = [
    "# Credits",
    "",
    "The roads of 1490 (`roads.bin.zst`), made by `npm run roads:build` from:",
    "",
    `- ${source.title}: [${source.authors ?? "Itiner-e"}](${source.page}), ${source.version ?? ""}; ${licence}; ${source.use}.`,
    "",
    "Itiner-e's courses are grouped by their own name, rank and certainty; only the roads with a point in Europe are",
    "kept, and each line is simplified to a quarter of a map pixel in the map's own projection (Miller cylindrical,",
    "8192 x 4096). The great roads of 1490, their names, courses by towns and the evidence they were still in use in",
    "1490 are chosen by hand in `data/map/roads-1490.json`.",
    "",
    "The courses Itiner-e lacks (the medieval pilgrimage and trade roads, and the last stretches of the named roads)",
    "are drawn by hand in `data/map/roads-1490.json` and walked over the terrain the game already uses",
    "(`godot/data/terrain/height.i16.zst`) by a least-cost path that keeps to the valleys and away from the steep",
    "slopes; those stretches are marked `hand` in the file. The terrain's own sources are credited in",
    "`scripts/terrain/sources.json`.",
    "",
  ];
  writeFileSync(CREDITS, lines.join("\n"));
}

// Run only as the script, not when the tests import its paths and constants.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
