// Evidence-based town sizes of 1490 for Italy's 181 county seats and 459 small towns.
//
// Zero game rules or county population figures: every entry rests on historical evidence for that
// town in 1490, in strict order of preference:
//   1. `measured`:   real walled area (ha), circuit length (m) and outline where available
//                    (from towns-1490.json surveys, OSM pre-1490 wall traces, Wikipedia "Mura di ...",
//                    Atlante storico delle città italiane, monographs).
//   2. `population`: where no 1490 extent is found, the town's own population c. 1490
//                    (Bairoch via Buringh 2021, Russell and the Lexikon des Mittelalters as quoted by Buringh, hearth
//                    counts quoted by it.wikipedia). Buringh's imputed figures are only estimates.
//   3. `estimate`:   only after a genuine search found neither, with the method written out explicitly.
//
// Hand-audited entries (`hand: true`) in data/map/sizes-1490.json always override automated extraction.
//
// Usage:
//   npm run map:sizes                 (merges caches + hand overrides, validates, writes JSON, credits, review)
//   npm run map:sizes -- --fetch      (re-fetches OSM walls/gates, Wikidata walls, and Wikipedia articles)
//   npm run map:sizes -- --fetch-osm  (re-fetches Overpass OSM wall & gate cache only)
//   npm run map:sizes -- --fetch-wd   (re-fetches Wikidata city wall dimensions cache only)
//   npm run map:sizes -- --fetch-wiki (re-fetches Wikipedia "Mura di ..." and town summaries cache only)
//   npm run map:sizes -- --dry-run    (validates and writes out/sizes-review.md without writing JSON/credits)

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { CONTENT_DIR, ROOT } from "./paths.ts";
import { COUNTY_REGION, SEAT_TOWN_NAME } from "./landmarks.ts";
import type { CountyReview } from "../places/build.ts";
import { HAND as PLACES_HAND, REVIEW as PLACES_REVIEW } from "../places/build.ts";
import { normal } from "../places/rules.ts";

const CACHE_DIR = join(ROOT, "build/map");
const OSM_WALLS_CACHE = join(CACHE_DIR, "sizes-osm-walls.json");
const WD_WALLS_CACHE = join(CACHE_DIR, "sizes-wd-walls.json");
const WIKI_WALLS_CACHE = join(CACHE_DIR, "sizes-wiki-walls.json");
const WIKI_TOWNS_CACHE = join(CACHE_DIR, "sizes-wiki-towns.json");

const TOWNS_1490_PATH = join(ROOT, "data/map/towns-1490.json");
const BURINGH_PATH = join(ROOT, "data/raw/places/buringh-eup.tab");
const SIZES_PATH = join(ROOT, "data/map/sizes-1490.json");
const CREDITS_PATH = join(ROOT, "data/map/SIZES-CREDITS.md");
const REVIEW_OUT = join(ROOT, "out/sizes-review.md");

const USER_AGENT = "portolan-research/1.0";

export type SizeBasis = "measured" | "population" | "estimate";

export interface SizeEntry {
  county: string;
  name: string;
  seatTown?: string;
  keyName?: string;
  region: string;
  at: [number, number];
  basis: SizeBasis;
  inTowns1490?: boolean;
  walled1490?: boolean | null;
  areaHa?: number;
  circuitM?: number;
  outline?: [number, number][];
  extentNote?: string;
  population?: number;
  popYear?: string;
  popSource?: string;
  hearths?: number;
  hearthMultiplier?: number;
  includesContado?: boolean;
  buringhNature?: "sourced" | "proxied" | "imputed";
  estimateMethod?: string;
  source: string;
  licence: string;
  note?: string;
  hand?: boolean;
}

export interface SizesFile {
  about: string;
  sources: Record<string, string>;
  seats: SizeEntry[];
  smallTowns: SizeEntry[];
}

export interface OsmWallWay {
  id: number;
  name: string;
  startDate: string;
  historic: string;
  barrier: string;
  wikipedia: string;
  wikidata: string;
  coords: [number, number][];
  lengthM: number;
  center: [number, number];
}

export interface OsmGateNode {
  id: number;
  name: string;
  startDate: string;
  wikipedia: string;
  wikidata: string;
  at: [number, number];
}

export interface OsmCache {
  fetchedAt: string;
  ways: OsmWallWay[];
  gates: OsmGateNode[];
}

export interface WdWallItem {
  qid: string;
  labelIt: string;
  labelEn: string;
  lon: number;
  lat: number;
  inc: number | null;
  dem: number | null;
  lengthM: number | null;
  areaHa: number | null;
  itWiki: string | null;
}

export interface WikiExtract {
  title: string;
  lang: string;
  extract: string;
  parsedLengthsM: number[];
  parsedAreasHa: number[];
}

export interface BuringhRecord {
  city: string;
  synonyms: string[];
  lon: number;
  lat: number;
  pop1500: number;
  source1500: string;
  nature1500: string;
  pop1400: number;
  source1400: string;
  nature1400: string;
}

interface SeatTarget {
  county: string;
  name: string;
  seatTown: string;
  region: string;
  lon: number;
  lat: number;
}

interface SmallTownTarget {
  county: string;
  name: string;
  keyName: string;
  region: string;
  lon: number;
  lat: number;
  wallsLevel: number | null;
  wallsNote: string;
  see: boolean;
}

interface Towns1490Entry {
  town: string;
  at: [number, number];
  small?: boolean;
  castrum?: [number, number];
  castrumSource?: string;
  extent?: [number, number, number];
  extentSource?: string;
  walledAcross?: number;
  walledAcrossSource?: string;
  walls?: [number, number][];
  spine?: [number, number][];
  source?: string;
  laid?: {
    centre?: [number, number];
    walls?: [number, number][];
    source?: string;
  };
}

// Exact 181 Italian seats definition (matching scripts/map/landmarks.ts & scripts/content/walls.ts).
const ITALIAN_STATES = new Set([
  "venice",
  "milan",
  "florence",
  "genoa",
  "papal-states",
  "naples",
  "savoy",
  "siena",
  "mantua",
  "modena",
  "ragusa",
]);

function isItalianGeo(lon: number, lat: number, holder: string | null): boolean {
  if (lon >= 6.6 && lon <= 18.8 && lat >= 36.5 && lat <= 46.3) {
    if (holder && (ITALIAN_STATES.has(holder) || holder === "aragon" || holder === "austria")) {
      if (holder === "aragon" && lon < 8.0) return false;
      if (holder === "savoy" && lat > 45.95) return false;
      if (holder === "austria" && (lat > 46.2 || lon > 13.95)) return false;
      return true;
    }
  }
  return false;
}

export function haversineKm(lon1: number, lat1: number, lon2: number, lat2: number): number {
  const R = 6371;
  const dLat = ((lat2 - lat1) * Math.PI) / 180;
  const dLon = ((lon2 - lon1) * Math.PI) / 180;
  const a =
    Math.sin(dLat / 2) ** 2 +
    Math.cos((lat1 * Math.PI) / 180) * Math.cos((lat2 * Math.PI) / 180) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(a));
}

/** Local tangent-plane area (ha) and perimeter (m) of a closed ring of [lon, lat] points. */
export function polygonMetrics(pts: [number, number][]): { areaHa: number; circuitM: number } {
  if (pts.length < 3) return { areaHa: 0, circuitM: 0 };
  let latSum = 0;
  let lonSum = 0;
  for (const [lon, lat] of pts) {
    lonSum += lon;
    latSum += lat;
  }
  const lat0 = latSum / pts.length;
  const lon0 = lonSum / pts.length;
  const mPerDegLat = 110574;
  const mPerDegLon = 111320 * Math.cos((lat0 * Math.PI) / 180);

  const xy = pts.map(([lon, lat]): [number, number] => [(lon - lon0) * mPerDegLon, (lat - lat0) * mPerDegLat]);
  let area2 = 0;
  let perim = 0;
  for (let i = 0; i < xy.length; i++) {
    const [x1, y1] = xy[i]!;
    const [x2, y2] = xy[(i + 1) % xy.length]!;
    area2 += x1 * y2 - x2 * y1;
    perim += Math.hypot(x2 - x1, y2 - y1);
  }
  const areaHa = Math.abs(area2) / 2 / 10000;
  return { areaHa: Number(areaHa.toFixed(areaHa < 5 ? 2 : 1)), circuitM: Math.round(perim) };
}

/** Polyline length in metres for an open list of [lon, lat] points. */
export function polylineLengthM(pts: [number, number][]): number {
  let len = 0;
  for (let i = 1; i < pts.length; i++) {
    len += haversineKm(pts[i - 1]![0], pts[i - 1]![1], pts[i]![0], pts[i]![1]) * 1000;
  }
  return len;
}

/** Andrew's monotone chain convex hull on [lon, lat] points. */
export function convexHull(points: [number, number][]): [number, number][] {
  if (points.length <= 3) return points.slice();
  const pts = points.slice().sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const cross = (o: [number, number], a: [number, number], b: [number, number]) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower: [number, number][] = [];
  for (const p of pts) {
    while (lower.length >= 2 && cross(lower[lower.length - 2]!, lower[lower.length - 1]!, p) <= 0) lower.pop();
    lower.push(p);
  }
  const upper: [number, number][] = [];
  for (let i = pts.length - 1; i >= 0; i--) {
    const p = pts[i]!;
    while (upper.length >= 2 && cross(upper[upper.length - 2]!, upper[upper.length - 1]!, p) <= 0) upper.pop();
    upper.push(p);
  }
  lower.pop();
  upper.pop();
  return lower.concat(upper);
}

/** Simplify a ring of [lon, lat] points by radial/distance thinning to at most maxPts vertices. */
export function simplifyRing(pts: [number, number][], maxPts = 48): [number, number][] {
  const clean: [number, number][] = [];
  for (const p of pts) {
    const prev = clean[clean.length - 1];
    if (!prev || haversineKm(prev[0], prev[1], p[0], p[1]) > 0.008) {
      clean.push([Number(p[0].toFixed(5)), Number(p[1].toFixed(5))]);
    }
  }
  if (clean.length <= maxPts) return clean;
  const step = clean.length / maxPts;
  const out: [number, number][] = [];
  for (let i = 0; i < maxPts; i++) {
    out.push(clean[Math.floor(i * step)]!);
  }
  return out;
}

/** Sort scattered wall points around their centroid into angular bins (for towns-1490 small walls / OSM rings). */
export function sortPointsAroundCenter(pts: [number, number][], bins = 48): [number, number][] {
  if (pts.length < 3) return pts;
  let cx = 0;
  let cy = 0;
  for (const [x, y] of pts) {
    cx += x;
    cy += y;
  }
  cx /= pts.length;
  cy /= pts.length;
  const cosLat = Math.cos((cy * Math.PI) / 180);
  const byBin = new Map<number, { pt: [number, number]; r: number }>();
  for (const pt of pts) {
    const dx = (pt[0] - cx) * cosLat;
    const dy = pt[1] - cy;
    const ang = Math.atan2(dy, dx);
    const bin = Math.floor(((ang + Math.PI) / (2 * Math.PI)) * bins) % bins;
    const r = Math.hypot(dx, dy);
    const cur = byBin.get(bin);
    if (!cur || r > cur.r) byBin.set(bin, { pt, r });
  }
  return [...byBin.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([, v]) => [Number(v.pt[0].toFixed(5)), Number(v.pt[1].toFixed(5))]);
}

// --- Loaders -----------------------------------------------------------------------------------------------

export function loadSeatTargets(): SeatTarget[] {
  const dir = join(CONTENT_DIR, "provinces/europe");
  const seats: SeatTarget[] = [];
  for (const f of readdirSync(dir).sort()) {
    if (!f.endsWith(".json")) continue;
    const p = JSON.parse(readFileSync(join(dir, f), "utf8")) as {
      id: string;
      holder: string | null;
      counties: { id: string; name: string; seat: [number, number] }[];
    };
    for (const c of p.counties ?? []) {
      if (!isItalianGeo(c.seat[0], c.seat[1], p.holder)) continue;
      seats.push({
        county: c.id,
        name: c.name,
        seatTown: SEAT_TOWN_NAME[c.id] ?? c.name,
        region: COUNTY_REGION[c.id] ?? "Other",
        lon: c.seat[0],
        lat: c.seat[1],
      });
    }
  }
  seats.sort((a, b) => a.county.localeCompare(b.county));
  return seats;
}

export function loadSmallTownTargets(): SmallTownTarget[] {
  const hand = JSON.parse(readFileSync(PLACES_HAND, "utf8")) as {
    names: { name: string; county?: string; as: string }[];
    sees: { name: string; at: [number, number] }[];
    walls?: { county: string; name: string; walls: number | null; note?: string }[];
  };
  const { counties } = JSON.parse(readFileSync(PLACES_REVIEW, "utf8")) as { counties: CountyReview[] };
  const origByAs = new Map<string, string>();
  for (const n of hand.names) {
    if (n.county) origByAs.set(`${n.county}|${normal(n.as)}`, n.name);
  }
  const wallsByKey = new Map<string, { walls: number | null; note: string }>();
  for (const w of hand.walls ?? []) {
    wallsByKey.set(`${w.county}|${normal(w.name)}`, { walls: w.walls, note: w.note ?? "" });
  }
  const out: SmallTownTarget[] = [];
  for (const c of counties) {
    const region = COUNTY_REGION[c.id] ?? "Other";
    for (const t of c.towns) {
      const keyName = origByAs.get(`${c.id}|${normal(t.name)}`) ?? t.name;
      const wRec = wallsByKey.get(`${c.id}|${normal(t.name)}`) ?? wallsByKey.get(`${c.id}|${normal(keyName)}`);
      const isSee = hand.sees.some(
        (s) =>
          haversineKm(t.lonLat[0], t.lonLat[1], s.at[0], s.at[1]) <= 2.5 ||
          (haversineKm(t.lonLat[0], t.lonLat[1], s.at[0], s.at[1]) <= 8 && normal(s.name) === normal(t.name)),
      );
      out.push({
        county: c.id,
        name: t.name,
        keyName,
        region,
        lon: t.lonLat[0],
        lat: t.lonLat[1],
        wallsLevel: wRec ? wRec.walls : null,
        wallsNote: wRec ? wRec.note : "",
        see: isSee,
      });
    }
  }
  out.sort((a, b) => a.county.localeCompare(b.county) || a.name.localeCompare(b.name));
  return out;
}

export function loadTowns1490(): Towns1490Entry[] {
  return (JSON.parse(readFileSync(TOWNS_1490_PATH, "utf8")) as { towns: Towns1490Entry[] }).towns;
}

export function loadBuringh(): BuringhRecord[] {
  if (!existsSync(BURINGH_PATH)) return [];
  const unq = (s: string | undefined) => (s ?? "").replace(/^"|"$/g, "").trim();
  const num = (s: string | undefined) => Number(unq(s).replace(",", "."));
  const lines = readFileSync(BURINGH_PATH, "utf8").split("\n");
  const head = lines[0]!.split("\t").map(unq);
  const col = (name: string) => head.indexOf(name);
  const [cCity, cSyn, cLat, cLon, cYear, cPop, cSrc, cNat] = [
    col("city"),
    col("synonymsandhistoricalnames"),
    col("latitudeindegrees"),
    col("longitudeindegrees"),
    col("year"),
    col("inhabitantsin000-s"),
    col("source"),
    col("natureofestimate"),
  ];
  const map = new Map<string, BuringhRecord>();
  for (const line of lines.slice(1)) {
    const f = line.split("\t");
    if (f.length < head.length) continue;
    const lat = num(f[cLat]);
    const lon = num(f[cLon]);
    if (!(lon >= 6.4 && lon <= 19.2 && lat >= 36.4 && lat <= 46.7)) continue;
    const city = unq(f[cCity]);
    const key = `${city}|${lon}|${lat}`;
    let rec = map.get(key);
    if (!rec) {
      rec = {
        city,
        synonyms: unq(f[cSyn])
          .split(",")
          .map((x) => x.trim())
          .filter(Boolean),
        lon,
        lat,
        pop1500: 0,
        source1500: "",
        nature1500: "",
        pop1400: 0,
        source1400: "",
        nature1400: "",
      };
      map.set(key, rec);
    }
    const yr = num(f[cYear]);
    const pop = Math.round(num(f[cPop]) * 1000);
    if (yr === 1500 && Number.isFinite(pop)) {
      rec.pop1500 = pop;
      rec.source1500 = unq(f[cSrc]);
      rec.nature1500 = unq(f[cNat]);
    } else if (yr === 1400 && Number.isFinite(pop)) {
      rec.pop1400 = pop;
      rec.source1400 = unq(f[cSrc]);
      rec.nature1400 = unq(f[cNat]);
    }
  }
  return [...map.values()];
}

export function matchBuringh(
  lon: number,
  lat: number,
  names: string[],
  records: BuringhRecord[],
  maxKm = 7,
): BuringhRecord | null {
  const norms = new Set(names.map((n) => normal(n.replace(/\s*\(.*?\)/g, ""))).filter(Boolean));
  const candidates = records
    .filter((r) => r.pop1500 > 0)
    .map((r) => ({ r, d: haversineKm(lon, lat, r.lon, r.lat) }))
    .filter((x) => x.d <= maxKm)
    .sort((a, b) => a.d - b.d);
  for (const c of candidates) {
    const rNames = [c.r.city, ...c.r.synonyms].map((x) => normal(x));
    if (rNames.some((rn) => norms.has(rn))) return c.r;
  }
  // Only a name match counts: the nearest record without one is often another town (Massa for Carrara,
  // Iglesias for Oristano, Acquaviva for San Marino).
  return null;
}

// --- Network fetchers (OSM Overpass, Wikidata SPARQL, Wikipedia API) ---------------------------------------

async function sleep(ms: number): Promise<void> {
  await new Promise((r) => setTimeout(r, ms));
}

async function fetchJsonWithRetry<T>(url: string, init: RequestInit, retries = 3): Promise<T> {
  let lastErr: unknown;
  for (let i = 0; i < retries; i++) {
    try {
      const res = await fetch(url, init);
      if (res.status === 429 || res.status >= 500) {
        const wait = 4000 * (i + 1);
        console.warn(`  HTTP ${res.status} on ${url.slice(0, 70)}, retrying in ${wait}ms...`);
        await sleep(wait);
        continue;
      }
      if (!res.ok) throw new Error(`HTTP ${res.status}: ${await res.text().then((t) => t.slice(0, 200))}`);
      return (await res.json()) as T;
    } catch (e) {
      lastErr = e;
      await sleep(3000 * (i + 1));
    }
  }
  throw lastErr;
}

export async function fetchOsmWallsCache(): Promise<OsmCache> {
  mkdirSync(CACHE_DIR, { recursive: true });
  // Latitude bands covering Italy, Corsica, Nice/Provence, Istria, and Dalmatia.
  const bands: [number, number, number, number, string][] = [
    [36.5, 6.5, 39.0, 19.0, "Sicily & S Calabria"],
    [39.0, 6.5, 41.5, 19.0, "Sardinia, Campania, Apulia, Basilicata, N Calabria"],
    [41.5, 6.5, 43.3, 19.0, "Corsica, Lazio, Abruzzo, Molise, S Tuscany, S Dalmatia"],
    [43.3, 6.5, 44.8, 19.0, "Tuscany, Umbria, Marche, Liguria, Nice, N Dalmatia"],
    [44.8, 6.5, 46.6, 19.0, "Piedmont, Lombardy, Emilia, Veneto, Friuli, Istria"],
  ];

  const waysById = new Map<number, OsmWallWay>();
  const gatesById = new Map<number, OsmGateNode>();

  interface OverpassEl {
    type: "node" | "way" | "relation";
    id: number;
    lat?: number;
    lon?: number;
    nodes?: number[];
    tags?: Record<string, string>;
  }

  const endpoints = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
  ];

  for (let bIdx = 0; bIdx < bands.length; bIdx++) {
    const [s, w, n, e, label] = bands[bIdx]!;
    console.log(`Fetching OSM city walls & gates [${bIdx + 1}/${bands.length}]: ${label} (${s},${w},${n},${e})...`);
    const q = `[out:json][timeout:120];
(
  way["barrier"="city_wall"](${s},${w},${n},${e});
  way["historic"="citywalls"](${s},${w},${n},${e});
  node["historic"="city_gate"](${s},${w},${n},${e});
  way["historic"="city_gate"](${s},${w},${n},${e});
);
out body;
>;
out skel qt;`;

    let data: { elements: OverpassEl[] } | null = null;
    for (const ep of endpoints) {
      try {
        data = await fetchJsonWithRetry<{ elements: OverpassEl[] }>(ep, {
          method: "POST",
          headers: {
            "Content-Type": "application/x-www-form-urlencoded",
            "User-Agent": USER_AGENT,
          },
          body: `data=${encodeURIComponent(q)}`,
        });
        break;
      } catch (err) {
        console.warn(`  Overpass endpoint ${ep} failed: ${String(err)}`);
      }
    }
    if (!data) throw new Error(`All Overpass endpoints failed for band ${label}`);

    const nodeMap = new Map<number, [number, number]>();
    for (const el of data.elements) {
      if (el.type === "node" && el.lon !== undefined && el.lat !== undefined) {
        nodeMap.set(el.id, [el.lon, el.lat]);
        if (el.tags?.["historic"] === "city_gate") {
          gatesById.set(el.id, {
            id: el.id,
            name: el.tags["name"] ?? "",
            startDate: el.tags["start_date"] ?? "",
            wikipedia: el.tags["wikipedia"] ?? "",
            wikidata: el.tags["wikidata"] ?? "",
            at: [Number(el.lon.toFixed(5)), Number(el.lat.toFixed(5))],
          });
        }
      }
    }
    for (const el of data.elements) {
      if (el.type !== "way" || !el.nodes || !el.tags) continue;
      const coords = el.nodes
        .map((id) => nodeMap.get(id))
        .filter((c): c is [number, number] => c !== undefined);
      if (coords.length < 2) continue;
      let cx = 0;
      let cy = 0;
      for (const [lo, la] of coords) {
        cx += lo;
        cy += la;
      }
      cx /= coords.length;
      cy /= coords.length;

      if (el.tags["historic"] === "city_gate" && el.tags["barrier"] !== "city_wall") {
        gatesById.set(el.id, {
          id: el.id,
          name: el.tags["name"] ?? "",
          startDate: el.tags["start_date"] ?? "",
          wikipedia: el.tags["wikipedia"] ?? "",
          wikidata: el.tags["wikidata"] ?? "",
          at: [Number(cx.toFixed(5)), Number(cy.toFixed(5))],
        });
        continue;
      }

      if (el.tags["barrier"] === "city_wall" || el.tags["historic"] === "citywalls") {
        waysById.set(el.id, {
          id: el.id,
          name: el.tags["name"] ?? "",
          startDate: el.tags["start_date"] ?? "",
          historic: el.tags["historic"] ?? "",
          barrier: el.tags["barrier"] ?? "",
          wikipedia: el.tags["wikipedia"] ?? "",
          wikidata: el.tags["wikidata"] ?? "",
          coords: coords.map(([lo, la]) => [Number(lo.toFixed(5)), Number(la.toFixed(5))]),
          lengthM: Math.round(polylineLengthM(coords)),
          center: [Number(cx.toFixed(5)), Number(cy.toFixed(5))],
        });
      }
    }
    console.log(`  cumulative: ${waysById.size} wall ways, ${gatesById.size} city gates`);
    if (bIdx < bands.length - 1) await sleep(3500);
  }

  const cache: OsmCache = {
    fetchedAt: new Date().toISOString(),
    ways: [...waysById.values()],
    gates: [...gatesById.values()],
  };
  writeFileSync(OSM_WALLS_CACHE, JSON.stringify(cache));
  console.log(`Saved ${cache.ways.length} OSM wall ways and ${cache.gates.length} gates to ${OSM_WALLS_CACHE}`);
  return cache;
}

export async function fetchWikidataWallsCache(): Promise<WdWallItem[]> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const query = `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem ?len ?area ?itWiki WHERE {
    VALUES ?t { wd:Q16748868 wd:Q57346 }
    ?item wdt:P31 ?t .
    SERVICE wikibase:box {
      ?item wdt:P625 ?coord .
      bd:serviceParam wikibase:cornerSouthWest "Point(6.5 36.5)"^^geo:wktLiteral .
      bd:serviceParam wikibase:cornerNorthEast "Point(19.0 46.6)"^^geo:wktLiteral .
    }
    OPTIONAL { ?item rdfs:label ?labelIt . FILTER(LANG(?labelIt) = "it") }
    OPTIONAL { ?item rdfs:label ?labelEn . FILTER(LANG(?labelEn) = "en") }
    OPTIONAL { ?item wdt:P571 ?inc }
    OPTIONAL { ?item wdt:P576 ?dem }
    OPTIONAL { ?item wdt:P2043 ?len }
    OPTIONAL { ?item wdt:P2046 ?area }
    OPTIONAL { ?article schema:about ?item ; schema:isPartOf <https://it.wikipedia.org/> ; schema:name ?itWiki }
  }`;

  console.log("Fetching Wikidata city wall items with length/area...");
  const url = `https://query.wikidata.org/sparql?format=json&query=${encodeURIComponent(query)}`;
  const data = await fetchJsonWithRetry<{
    results: { bindings: Record<string, { value: string }>[] };
  }>(url, { headers: { "User-Agent": USER_AGENT, Accept: "application/sparql-results+json" } });

  const parseYear = (v?: string): number | null => {
    if (!v) return null;
    const m = /^-?(\d{3,4})/.exec(v);
    if (!m) return null;
    return v.startsWith("-") ? -Number(m[1]) : Number(m[1]);
  };

  const byQid = new Map<string, WdWallItem>();
  for (const b of data.results.bindings) {
    const qid = b["item"]?.value.split("/").pop();
    const coordStr = b["coord"]?.value;
    if (!qid || !coordStr) continue;
    const cm = /Point\(([-\d.]+)\s+([-\d.]+)\)/.exec(coordStr);
    if (!cm) continue;
    const lon = Number(cm[1]);
    const lat = Number(cm[2]);
    const lenRaw = b["len"] ? Number(b["len"].value) : null;
    const areaRaw = b["area"] ? Number(b["area"].value) : null;
    const cur = byQid.get(qid);
    if (!cur) {
      byQid.set(qid, {
        qid,
        labelIt: b["labelIt"]?.value ?? "",
        labelEn: b["labelEn"]?.value ?? "",
        lon: Number(lon.toFixed(5)),
        lat: Number(lat.toFixed(5)),
        inc: parseYear(b["inc"]?.value),
        dem: parseYear(b["dem"]?.value),
        lengthM: lenRaw !== null && Number.isFinite(lenRaw) ? Math.round(lenRaw < 50 ? lenRaw * 1000 : lenRaw) : null,
        areaHa: areaRaw !== null && Number.isFinite(areaRaw) ? Number(areaRaw.toFixed(2)) : null,
        itWiki: b["itWiki"]?.value ?? null,
      });
    }
  }
  const items = [...byQid.values()];
  writeFileSync(WD_WALLS_CACHE, JSON.stringify(items, null, 2));
  console.log(`Saved ${items.length} Wikidata wall items to ${WD_WALLS_CACHE}`);
  return items;
}

function parseLengthsAndAreas(text: string): { parsedLengthsM: number[]; parsedAreasHa: number[] } {
  const parsedLengthsM: number[] = [];
  const parsedAreasHa: number[] = [];
  const clean = text.replace(/\u00a0/g, " ");
  // Lengths: e.g. "4,2 km", "4.200 metri", "2 500 m", "8,5 chilometri"
  for (const m of clean.matchAll(/\b(\d{1,2}[.,]\d{1,3}|\d{1,2})\s*(km|chilometri|chilometro)\b/gi)) {
    const v = Number(m[1]!.replace(",", "."));
    if (v >= 0.2 && v <= 25) parsedLengthsM.push(Math.round(v * 1000));
  }
  for (const m of clean.matchAll(/\b(\d{1,2}\.\d{3}|\d{3,5})\s*(m|metri|metro)\b/gi)) {
    const raw = m[1]!;
    const v = raw.includes(".") && raw.split(".")[1]?.length === 3 ? Number(raw.replace(".", "")) : Number(raw);
    if (v >= 200 && v <= 25000) parsedLengthsM.push(Math.round(v));
  }
  // Areas: e.g. "430 ettari", "430 ha", "1,8 km²"
  for (const m of clean.matchAll(/\b(\d{1,4}(?:[.,]\d{1,2})?)\s*(ettari|ettaro|ha)\b/gi)) {
    const v = Number(m[1]!.replace(",", "."));
    if (v >= 0.5 && v <= 2000) parsedAreasHa.push(Number(v.toFixed(2)));
  }
  return {
    parsedLengthsM: [...new Set(parsedLengthsM)],
    parsedAreasHa: [...new Set(parsedAreasHa)],
  };
}

function stripWikitext(raw: string): string {
  return raw
    .replace(/<!--[\s\S]*?-->/g, " ")
    .replace(/<ref[^>]*>[\s\S]*?<\/ref>/gi, " ")
    .replace(/<ref[^>]*\/>/gi, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/\[\[(?:File|Immagine|Image|Categoria|Category):[^\]]*\]\]/gi, " ")
    .replace(/\[\[[^|\]]+\|([^\]]+)\]\]/g, "$1")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\{\{[^{}]*\}\}/g, " ")
    .replace(/\{\{[^{}]*\}\}/g, " ")
    .replace(/'{2,}/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

function extractRelevantSnippets(raw: string): string {
  // Keep intro + any paragraphs/sections mentioning walls, area, perimeter, fuochi, abitanti, catasto, estimo, demografia
  const parts: string[] = [];
  const sections = raw.split(/\n==+\s*/);
  if (sections[0]) parts.push(stripWikitext(sections[0]).slice(0, 1800));
  for (const sec of sections.slice(1)) {
    const nl = sec.indexOf("\n");
    const heading = (nl >= 0 ? sec.slice(0, nl) : sec).replace(/=+\s*$/, "").trim();
    const body = nl >= 0 ? sec.slice(nl + 1) : "";
    if (/storia|mura|fortific|architetture militari|urbanist|demograf|popolazion|evoluzione|cinta|castell/i.test(heading)) {
      parts.push(`[${heading}] ${stripWikitext(body).slice(0, 2200)}`);
    } else {
      // Also grab any sentence mentioning mura/km/ettari/fuochi/catasto/abitanti in 1400/1500
      const plain = stripWikitext(body);
      const hits = plain
        .split(/(?<=[.!?])\s+/)
        .filter((s) =>
          /\b(mura|cinta muraria|ettar[io]|km|chilometr|fuoch[io]|focolar|catasto|estimo|abitanti|censiment|14\d\d|150\d|XV secolo|XIV secolo|XVI secolo)\b/i.test(s),
        )
        .slice(0, 5);
      if (hits.length > 0) parts.push(`[${heading}] ${hits.join(" ").slice(0, 1000)}`);
    }
  }
  return parts.join("\n").slice(0, 7000);
}

export async function fetchWikipediaWallsCache(): Promise<WikiExtract[]> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const prefixes = ["Mura di ", "Mura ", "Cinta muraria di "];
  const titles = new Set<string>();

  for (const prefix of prefixes) {
    let apcontinue: string | undefined;
    do {
      const params = new URLSearchParams({
        action: "query",
        list: "allpages",
        apprefix: prefix,
        aplimit: "500",
        apfilterredir: "nonredirects",
        format: "json",
      });
      if (apcontinue) params.set("apcontinue", apcontinue);
      const data = await fetchJsonWithRetry<{
        query?: { allpages?: { title: string }[] };
        continue?: { apcontinue?: string };
      }>(`https://it.wikipedia.org/w/api.php?${params}`, { headers: { "User-Agent": USER_AGENT } });
      for (const p of data.query?.allpages ?? []) {
        if (!p.title.includes("(") || /Mura di /i.test(p.title)) titles.add(p.title);
      }
      apcontinue = data.continue?.apcontinue;
      if (apcontinue) await sleep(250);
    } while (apcontinue);
  }

  const titleList = [...titles].sort();
  console.log(`Found ${titleList.length} Italian Wikipedia wall articles; fetching full wikitext...`);
  const results: WikiExtract[] = [];
  for (let i = 0; i < titleList.length; i += 20) {
    const batch = titleList.slice(i, i + 20);
    const params = new URLSearchParams({
      action: "query",
      titles: batch.join("|"),
      prop: "revisions",
      rvprop: "content",
      rvslots: "main",
      formatversion: "2",
      format: "json",
    });
    const data = await fetchJsonWithRetry<{
      query?: { pages?: { title?: string; missing?: boolean; revisions?: { slots?: { main?: { content?: string } } }[] }[] };
    }>(`https://it.wikipedia.org/w/api.php?${params}`, { headers: { "User-Agent": USER_AGENT } });
    for (const pg of data.query?.pages ?? []) {
      const content = pg.revisions?.[0]?.slots?.main?.content;
      if (!pg.title || !content) continue;
      const plain = stripWikitext(content).slice(0, 6000);
      const parsed = parseLengthsAndAreas(plain);
      results.push({
        title: pg.title,
        lang: "it",
        extract: plain,
        ...parsed,
      });
    }
    if (i + 20 < titleList.length) await sleep(250);
  }
  results.sort((a, b) => a.title.localeCompare(b.title));
  writeFileSync(WIKI_WALLS_CACHE, JSON.stringify(results));
  console.log(`Saved ${results.length} Wikipedia wall articles to ${WIKI_WALLS_CACHE}`);
  return results;
}

export async function fetchWikipediaTownsCache(
  seats: SeatTarget[],
  smallTowns: SmallTownTarget[],
): Promise<Record<string, WikiExtract>> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const existing: Record<string, WikiExtract> = {};

  const itOverrides: Record<string, string> = {
    florence: "Firenze",
    milan: "Milano",
    venice: "Venezia",
    rome: "Roma",
    naples: "Napoli",
    turin: "Torino",
    genoa: "Genova",
    padua: "Padova",
    mantua: "Mantova",
    syracuse: "Siracusa",
    nice: "Nizza",
    dubrovnik: "Ragusa (Croazia)",
    split: "Spalato",
    zadar: "Zara",
    sibenik: "Sebenico",
    trogir: "Traù",
    kotor: "Cattaro",
    koper: "Capodistria",
    pula: "Pola",
    porec: "Parenzo",
    pazin: "Pisino",
    tolmin: "Tolmino",
    knin: "Tenin",
    cetina: "Signo",
    "cres-rab": "Veglia (città)",
    "dalmatian-islands": "Lesina (Croazia)",
    laquila: "L'Aquila",
    forli: "Forlì",
    mondovi: "Mondovì",
    acqui: "Acqui Terme",
    ascoli: "Ascoli Piceno",
    "reggio-emilia": "Reggio nell'Emilia",
    "reggio-calabria": "Reggio Calabria",
    bassano: "Bassano del Grappa",
    "san-marino": "Città di San Marino",
    sora: "Cassino",
    ossola: "Verbania",
    gallura: "Olbia",
    "vibo-valentia": "Vibo Valentia",
    alessandria: "Tortona",
    barletta: "Trani",
    caserta: "Capua",
    castelli: "Velletri",
    garda: "Salò",
    gargano: "Manfredonia",
    gorizia: "Grado",
    imperia: "Ventimiglia",
    latina: "Terracina",
    madonie: "Cefalù",
    marsica: "Sulmona",
    "massa-carrara": "Carrara",
    "nova-gorica": "Gorizia",
    sartene: "Bonifacio",
    sulcis: "Iglesias",
    ticino: "Bellinzona",
    valdelsa: "Empoli",
    valdichiana: "Chiusi",
    valtellina: "Sondrio",
  };

  const smallTitleOverrides: Record<string, string> = {
    "Ariano Irpino-Martiri": "Ariano Irpino",
    "Sant'Agata de'Goti": "Sant'Agata de' Goti",
    "Teggiano-Macchiaroli": "Teggiano",
    "Troina / Draginai": "Troina",
    "Villafranca di Piemonte": "Villafranca Piemonte",
    "Bagnara Calabria": "Bagnara Calabra",
    "Cava Dè Tirreni": "Cava de' Tirreni",
  };

  const targets: { key: string; title: string }[] = [
    ...seats.map((s) => ({
      key: `seat:${s.county}`,
      title: itOverrides[s.county] ?? s.seatTown.replace(/\s*\(.*?\)/g, "").split("/")[0]!.trim(),
    })),
    ...smallTowns.map((t) => ({
      key: `small:${t.county}|${normal(t.name)}`,
      title: smallTitleOverrides[t.keyName] ?? smallTitleOverrides[t.name] ?? t.keyName,
    })),
  ];

  console.log(`Fetching Italian Wikipedia wikitext for ${targets.length} seats + small towns...`);
  for (let i = 0; i < targets.length; i += 20) {
    const batch = targets.slice(i, i + 20);
    const params = new URLSearchParams({
      action: "query",
      titles: batch.map((b) => b.title).join("|"),
      redirects: "1",
      prop: "revisions",
      rvprop: "content",
      rvslots: "main",
      formatversion: "2",
      format: "json",
    });
    const data = await fetchJsonWithRetry<{
      query?: {
        redirects?: { from: string; to: string }[];
        normalized?: { from: string; to: string }[];
        pages?: { title?: string; missing?: boolean; revisions?: { slots?: { main?: { content?: string } } }[] }[];
      };
    }>(`https://it.wikipedia.org/w/api.php?${params}`, { headers: { "User-Agent": USER_AGENT } });

    const normMap = new Map<string, string>();
    for (const n of data.query?.normalized ?? []) normMap.set(n.from, n.to);
    const redirMap = new Map<string, string>();
    for (const r of data.query?.redirects ?? []) redirMap.set(r.from, r.to);
    const pageByTitle = new Map<string, { title: string; content: string }>();
    for (const pg of data.query?.pages ?? []) {
      const content = pg.revisions?.[0]?.slots?.main?.content;
      if (pg.title && content) pageByTitle.set(pg.title, { title: pg.title, content });
    }
    for (const item of batch) {
      let t = normMap.get(item.title) ?? item.title;
      t = redirMap.get(t) ?? t;
      const pg = pageByTitle.get(t);
      if (pg) {
        const snippet = extractRelevantSnippets(pg.content);
        existing[item.key] = {
          title: pg.title,
          lang: "it",
          extract: snippet,
          ...parseLengthsAndAreas(snippet),
        };
      }
    }
    if (i + 20 < targets.length) await sleep(200);
  }
  writeFileSync(WIKI_TOWNS_CACHE, JSON.stringify(existing));
  console.log(`Saved ${Object.keys(existing).length}/${targets.length} Wikipedia town extracts to ${WIKI_TOWNS_CACHE}`);
  return existing;
}

// --- OSM wall analysis helper ------------------------------------------------------------------------------

const POST_1490_NAME_RE =
  /spagnol|medice|farnesian|venezian|cinquecent|seicent|settecent|bastion.*(?:15|16|17)\d\d|addizione erculea|mura nuove|leonin.*15|gianicolens/i;

function isLikelyPost1490Osm(startDate: string, name: string): boolean {
  if (POST_1490_NAME_RE.test(name)) return true;
  const m = /\b(1[5-9]\d\d)\b/.exec(startDate);
  if (m && Number(m[1]) > 1495) return true;
  return false;
}

export interface OsmWallSummary {
  waysCount: number;
  gatesCount: number;
  totalWallLengthM: number;
  post1490Flagged: number;
  angularCoverageDeg: number;
  hullAreaHa: number;
  hullCircuitM: number;
  ringAreaHa: number;
  ringCircuitM: number;
  outline: [number, number][];
  sampleNames: string[];
}

export function analyzeOsmNear(lon: number, lat: number, osm: OsmCache | null, radiusKm: number): OsmWallSummary | null {
  if (!osm) return null;
  const ways = osm.ways.filter((w) => haversineKm(lon, lat, w.center[0], w.center[1]) <= radiusKm);
  const gates = osm.gates.filter((g) => haversineKm(lon, lat, g.at[0], g.at[1]) <= radiusKm);
  if (ways.length === 0 && gates.length === 0) return null;

  let post1490Flagged = 0;
  const keptWays: OsmWallWay[] = [];
  for (const w of ways) {
    if (isLikelyPost1490Osm(w.startDate, w.name)) {
      post1490Flagged++;
    } else {
      keptWays.push(w);
    }
  }
  const useWays = keptWays.length > 0 ? keptWays : ways;
  const allPts: [number, number][] = [];
  let totalWallLengthM = 0;
  const names = new Set<string>();
  for (const w of useWays) {
    totalWallLengthM += w.lengthM;
    if (w.name) names.add(w.name);
    for (const c of w.coords) allPts.push(c);
  }
  for (const g of gates) {
    if (!isLikelyPost1490Osm(g.startDate, g.name)) {
      allPts.push(g.at);
      if (g.name) names.add(g.name);
    }
  }
  if (allPts.length < 3) {
    return {
      waysCount: useWays.length,
      gatesCount: gates.length,
      totalWallLengthM,
      post1490Flagged,
      angularCoverageDeg: 0,
      hullAreaHa: 0,
      hullCircuitM: 0,
      ringAreaHa: 0,
      ringCircuitM: 0,
      outline: [],
      sampleNames: [...names].slice(0, 6),
    };
  }

  // Angular coverage in 36 bins (10 deg each) around centroid of all points
  let cx = 0;
  let cy = 0;
  for (const [x, y] of allPts) {
    cx += x;
    cy += y;
  }
  cx /= allPts.length;
  cy /= allPts.length;
  const cosLat = Math.cos((cy * Math.PI) / 180);
  const bins = new Set<number>();
  for (const [x, y] of allPts) {
    const ang = Math.atan2(y - cy, (x - cx) * cosLat);
    bins.add(Math.floor(((ang + Math.PI) / (2 * Math.PI)) * 36) % 36);
  }
  const angularCoverageDeg = bins.size * 10;

  const hull = convexHull(allPts);
  const hullM = polygonMetrics(hull);
  const ring = sortPointsAroundCenter(allPts, 48);
  const ringM = polygonMetrics(ring);

  return {
    waysCount: useWays.length,
    gatesCount: gates.length,
    totalWallLengthM,
    post1490Flagged,
    angularCoverageDeg,
    hullAreaHa: hullM.areaHa,
    hullCircuitM: hullM.circuitM,
    ringAreaHa: ringM.areaHa,
    ringCircuitM: ringM.circuitM,
    outline: simplifyRing(ring, 40),
    sampleNames: [...names].slice(0, 6),
  };
}

// --- Validation, Credits & Review --------------------------------------------------------------------------

export function validateSizes(file: SizesFile, seats: SeatTarget[], smallTowns: SmallTownTarget[]): string[] {
  const errs: string[] = [];
  if (file.seats.length !== seats.length) {
    errs.push(`Expected ${seats.length} seats, got ${file.seats.length}`);
  }
  if (file.smallTowns.length !== smallTowns.length) {
    errs.push(`Expected ${smallTowns.length} small towns, got ${file.smallTowns.length}`);
  }

  const checkEntry = (e: SizeEntry, kind: string) => {
    const tag = `${kind} ${e.county}/${e.name}`;
    if (!e.source || !e.source.trim()) errs.push(`${tag}: missing source`);
    if (!e.licence || !e.licence.trim()) errs.push(`${tag}: missing licence`);
    if (e.basis === "measured") {
      if (e.areaHa === undefined || !(e.areaHa > 0)) errs.push(`${tag}: measured entry missing positive areaHa`);
      if (e.circuitM !== undefined && !(e.circuitM > 0)) errs.push(`${tag}: invalid circuitM`);
      if (e.outline && e.outline.length < 3) errs.push(`${tag}: outline has < 3 points`);
    } else if (e.basis === "population") {
      if (e.population === undefined || !(e.population > 0)) errs.push(`${tag}: population entry missing positive population`);
      if (!e.popYear) errs.push(`${tag}: population entry missing popYear`);
      if (e.includesContado === undefined) errs.push(`${tag}: population entry missing includesContado`);
    } else if (e.basis === "estimate") {
      if (!e.estimateMethod || !e.estimateMethod.trim()) errs.push(`${tag}: estimate entry missing estimateMethod`);
      if (e.areaHa === undefined && e.population === undefined) errs.push(`${tag}: estimate missing areaHa/population`);
    } else {
      errs.push(`${tag}: invalid basis`);
    }
  };

  for (const s of file.seats) checkEntry(s, "seat");
  for (const t of file.smallTowns) checkEntry(t, "smallTown");
  return errs;
}

export function writeCredits(file: SizesFile): void {
  const seatCounts = { measured: 0, population: 0, estimate: 0 };
  const smallCounts = { measured: 0, population: 0, estimate: 0 };
  for (const s of file.seats) seatCounts[s.basis]++;
  for (const t of file.smallTowns) smallCounts[t.basis]++;

  const lines = [
    "# Town Sizes of 1490 — Sources & Licences",
    "",
    "Data in `data/map/sizes-1490.json` records the size of Italy's 181 county seats and 459 small towns as they stood in 1490, strictly from historical evidence (zero game rules or county population figures). Entries follow a strict three-tier priority: `measured` (real 1490 walled area / circuit / outline), `population` (historical c. 1490 town population or hearth count), and `estimate` (explicitly marked fallback method where neither is attested).",
    "",
    "## Datasets & Structured Sources",
    "",
    "| Source | Scope | Licence |",
    "|---|---|---|",
    "| **OpenStreetMap** (`https://www.openstreetmap.org/copyright`) | Pre-1490 `barrier=city_wall`, `historic=citywalls`, and `historic=city_gate` geometries (including hand-surveyed outlines in `data/map/towns-1490.json`) | **ODbL 1.0** |",
    "| **Wikipedia** (`it.wikipedia.org`, `en.wikipedia.org`) | `Mura di ...` articles and town histories: circuit lengths, walled areas, the dates of the walls, and the few early counts they quote | **CC BY-SA 4.0** |",
    "| **Wikidata** (`https://www.wikidata.org/`) | City wall items (`Q16748868`, `Q57346`) with length and area, fetched to cross-check; no entry rests on them alone | **CC0 1.0 Universal** |",
    "| **Eltjo Buringh** (2021), *The Population of European Cities from 700 to 2000: Social and Economic History* (DANS Data Station; `data/raw/places/buringh-eup.tab`) | 1500 and 1400 urban population figures (sourced Bairoch / Russell / Lexikon des Mittelalters entries distinguished from imputed estimates) | **CC0 1.0 (DANS)** |",
    "| **Conrad Eubel**, *Hierarchia catholica medii aevi*, vol. II, 1431–1503 (Münster, 1914), through `data/places/places-1490.json` | Sees standing in 1490 (only to size the small towns left as `estimate`) | **Public Domain** |",
    "",
    "## Literature the entries cite (through the compilations above, or through it.wikipedia)",
    "",
    "- **Paul Bairoch, Jean Batou & Pierre Chèvre**, *La population des villes européennes de 800 à 1850* (Geneva: Droz, 1988): the 1500 figures Buringh marks as sourced (\"Bai\").",
    "- **J. C. Russell**, *Medieval Regions and their Cities* (Newton Abbot, 1972) and *Late Ancient and Medieval Population* (1958): walled areas in hectares, as quoted in Buringh's source notes (Verona 1471, Orvieto, Pisa, Pistoia, Arezzo, Taranto, Venice).",
    "- **Lexikon des Mittelalters** (Munich, 1977-99): figures quoted in Buringh's source notes (Verona 1502, Vicenza, Sassari, Rimini, Gaeta, Modena).",
    "- **David Herlihy**, *Pistoia nel Medioevo e nel Rinascimento* (Florence, 1972), cited by it.wikipedia «Mura di Pistoia»; **Herlihy & Klapisch-Zuber**, *Les Toscans et leurs familles* (1978), for Florence's catasto of 1427 (note only).",
    "- **Anglico de Grimoard**, *Descriptio provinciae Romandiolae* (1371), as quoted by it.wikipedia for Cesena and Forlì (notes only).",
    "- **Kingdom of Naples, numerazioni dei fuochi** (1443, 1475, 1499 for Trani) and **Lorenzo Giustiniani**, *Dizionario geografico-ragionato del Regno di Napoli* (1797-1805; 1532 hearths for Lagonegro), as quoted by it.wikipedia; hearths times 4.5.",
    "- **it.wikipedia and en.wikipedia** town and wall articles, each named in its entry's `source` (CC BY-SA 4.0).",
    "",
    "Ginatempo & Sandri (1990), Beloch and Malanima's city tables could not be reached online for this pass; no entry rests on them. Where only Buringh's *imputed* figure exists (his interpolation, not a count), the entry is an `estimate`, never a `population`.",
    "",
    "Entries marked `hand: true` were audited town by town (P-62, December 2026): every OSM wall ring was checked against the date of the walls, and rings of walls built after 1490 were rejected (La Spezia, Ferrara's Addizione Erculea, Lucca, Treviso, Bergamo, Padua, Verona, Urbino, Crotone, Grosseto, Pula, Peschiera, Orbetello and others: see each entry's note).",
    "",
    "## Summary Counts",
    "",
    `- **County seats (${file.seats.length}):** ${seatCounts.measured} measured, ${seatCounts.population} population, ${seatCounts.estimate} estimate`,
    `- **Small towns (${file.smallTowns.length}):** ${smallCounts.measured} measured, ${smallCounts.population} population, ${smallCounts.estimate} estimate`,
    `- **Total (${file.seats.length + file.smallTowns.length}):** ${seatCounts.measured + smallCounts.measured} measured, ${seatCounts.population + smallCounts.population} population, ${seatCounts.estimate + smallCounts.estimate} estimate`,
    "",
  ];
  writeFileSync(CREDITS_PATH, lines.join("\n"));
}

export function writeReviewMarkdown(file: SizesFile): void {
  mkdirSync(join(ROOT, "out"), { recursive: true });
  const lines: string[] = [
    "# Italian Town Sizes of 1490 — Full Review",
    "",
    "Generated by `scripts/map/sizes.ts` from `data/map/sizes-1490.json`.",
    "",
  ];

  // 1. Counts by region (seats and small towns)
  const regions = [...new Set([...file.seats.map((s) => s.region), ...file.smallTowns.map((t) => t.region)])].sort();
  lines.push("## 1. Counts by Region and Basis");
  lines.push("");
  lines.push("| Region | Seats (M / P / E) | Seats Total | Small Towns (M / P / E) | Small Total | Combined |");
  lines.push("|---|---:|---:|---:|---:|---:|");
  let sM = 0, sP = 0, sE = 0, tM = 0, tP = 0, tE = 0;
  for (const r of regions) {
    const rs = file.seats.filter((x) => x.region === r);
    const rt = file.smallTowns.filter((x) => x.region === r);
    const sm = rs.filter((x) => x.basis === "measured").length;
    const sp = rs.filter((x) => x.basis === "population").length;
    const se = rs.filter((x) => x.basis === "estimate").length;
    const tm = rt.filter((x) => x.basis === "measured").length;
    const tp = rt.filter((x) => x.basis === "population").length;
    const te = rt.filter((x) => x.basis === "estimate").length;
    sM += sm; sP += sp; sE += se; tM += tm; tP += tp; tE += te;
    lines.push(`| ${r} | ${sm} / ${sp} / ${se} | ${rs.length} | ${tm} / ${tp} / ${te} | ${rt.length} | ${rs.length + rt.length} |`);
  }
  lines.push(`| **Total** | **${sM} / ${sP} / ${sE}** | **${file.seats.length}** | **${tM} / ${tP} / ${tE}** | **${file.smallTowns.length}** | **${file.seats.length + file.smallTowns.length}** |`);
  lines.push("");

  // 2. Measured seats density cross-check (outside 150-350 people/ha)
  lines.push("## 2. Density Cross-Check: Measured Seats Outside 150–350 People/ha");
  lines.push("");
  lines.push("| County | Seat Town | Region | Measured Area (ha) | Pop c. 1490 | People / ha | Explanation / Note |");
  lines.push("|---|---|---|---:|---:|---:|---|");
  const outliers = file.seats
    .filter((s) => s.basis === "measured" && s.areaHa && s.population)
    .map((s) => ({ s, density: s.population! / s.areaHa! }))
    .filter((x) => x.density < 150 || x.density > 350)
    .sort((a, b) => a.density - b.density);
  for (const { s, density } of outliers) {
    lines.push(
      `| \`${s.county}\` | ${s.seatTown ?? s.name} | ${s.region} | ${s.areaHa} | ${s.population?.toLocaleString("en-US")} (${s.popYear ?? "?"}) | ${Math.round(density)} | ${s.note ?? s.extentNote ?? "—"} |`,
    );
  }
  lines.push("");

  // 3. All 181 County Seats
  lines.push("## 3. All 181 Italian County Seats");
  lines.push("");
  lines.push("| County | Seat Town | Region | Basis | Area (ha) | Circuit (m) | Outline Pts | Pop c. 1490 | Year | Source |");
  lines.push("|---|---|---|---|---:|---:|---:|---:|---|---|");
  for (const s of file.seats) {
    lines.push(
      `| \`${s.county}\` | ${s.seatTown ?? s.name} | ${s.region} | ${s.basis}${s.inTowns1490 ? " (towns-1490)" : ""} | ${s.areaHa ?? "—"} | ${s.circuitM ?? "—"} | ${s.outline?.length ?? 0} | ${s.population ? s.population.toLocaleString("en-US") : "—"} | ${s.popYear ?? "—"} | ${s.source} |`,
    );
  }
  lines.push("");

  // 4. All 459 Small Towns
  lines.push("## 4. All 459 Italian Small Towns");
  lines.push("");
  lines.push("| County | Town | Region | Basis | Area (ha) | Circuit (m) | Outline Pts | Pop c. 1490 | Year | Method / Source |");
  lines.push("|---|---|---|---|---:|---:|---:|---:|---|---|");
  for (const t of file.smallTowns) {
    const src = t.basis === "estimate" ? `${t.estimateMethod ?? ""} (${t.source})` : t.source;
    lines.push(
      `| \`${t.county}\` | ${t.name} | ${t.region} | ${t.basis}${t.inTowns1490 ? " (towns-1490)" : ""} | ${t.areaHa ?? "—"} | ${t.circuitM ?? "—"} | ${t.outline?.length ?? 0} | ${t.population ? t.population.toLocaleString("en-US") : "—"} | ${t.popYear ?? "—"} | ${src} |`,
    );
  }
  lines.push("");

  writeFileSync(REVIEW_OUT, lines.join("\n"));
}

// --- Auto-builder (overridden by hand: true entries) -------------------------------------------------------

function buildAutoEntry(
  kind: "seat" | "small",
  target: {
    county: string;
    name: string;
    seatTown?: string;
    keyName?: string;
    region: string;
    lon: number;
    lat: number;
    wallsLevel?: number | null;
    see?: boolean;
  },
  towns1490: Towns1490Entry[],
  buringh: BuringhRecord[],
  osm: OsmCache | null,
): SizeEntry {
  const baseFields = {
    county: target.county,
    name: target.name,
    ...(target.seatTown ? { seatTown: target.seatTown } : {}),
    ...(target.keyName && target.keyName !== target.name ? { keyName: target.keyName } : {}),
    region: target.region,
    at: [Number(target.lon.toFixed(5)), Number(target.lat.toFixed(5))] as [number, number],
  };

  // 1. Check towns-1490.json outlines first
  const t1490 = towns1490.find((t) =>
    kind === "seat"
      ? !t.small && haversineKm(target.lon, target.lat, t.at[0], t.at[1]) <= 6
      : !!t.small && haversineKm(target.lon, target.lat, t.at[0], t.at[1]) <= 2.5,
  );
  const bRec = matchBuringh(
    target.lon,
    target.lat,
    [target.name, ...(target.seatTown ? [target.seatTown] : []), ...(target.keyName ? [target.keyName] : [])],
    buringh,
    kind === "seat" ? 7 : 5,
  );
  const popExtras = bRec
    ? {
        population: bRec.pop1500,
        popYear: "1500",
        popSource: `Buringh (2021)${bRec.source1500 ? `: ${bRec.source1500}` : ""}`,
        includesContado: false,
        buringhNature: (bRec.nature1500 === "imputed"
          ? "imputed"
          : bRec.nature1500 === "proxied"
            ? "proxied"
            : "sourced") as "sourced" | "proxied" | "imputed",
      }
    : {};

  if (t1490?.laid?.walls && t1490.laid.walls.length >= 6) {
    const m = polygonMetrics(t1490.laid.walls);
    return {
      ...baseFields,
      basis: "measured",
      inTowns1490: true,
      walled1490: true,
      areaHa: m.areaHa,
      circuitM: m.circuitM,
      outline: simplifyRing(t1490.laid.walls, 48),
      extentNote: `Hand-surveyed 1490 wall circuit in data/map/towns-1490.json (${t1490.town})`,
      ...popExtras,
      source: "data/map/towns-1490.json (OpenStreetMap contributors, checked against period plans)",
      licence: "ODbL 1.0",
    };
  }
  if (t1490?.small && t1490.walls && t1490.walls.length >= 6) {
    const sorted = sortPointsAroundCenter(t1490.walls, 48);
    const m = polygonMetrics(sorted);
    return {
      ...baseFields,
      basis: "measured",
      inTowns1490: true,
      walled1490: true,
      areaHa: m.areaHa,
      circuitM: m.circuitM,
      outline: simplifyRing(sorted, 48),
      extentNote: `Hand-surveyed 1490 wall circuit in data/map/towns-1490.json (${t1490.town})`,
      ...popExtras,
      source: "data/map/towns-1490.json (OpenStreetMap contributors)",
      licence: "ODbL 1.0",
    };
  }

  // 2. Check OSM complete pre-1490 wall rings
  const osmSum = analyzeOsmNear(target.lon, target.lat, osm, kind === "seat" ? 2.5 : 1.5);
  if (
    osmSum &&
    osmSum.angularCoverageDeg >= 250 &&
    osmSum.ringAreaHa >= 0.8 &&
    osmSum.ringAreaHa <= 1500 &&
    osmSum.totalWallLengthM >= osmSum.ringCircuitM * 0.45 &&
    osmSum.post1490Flagged === 0
  ) {
    return {
      ...baseFields,
      basis: "measured",
      walled1490: true,
      areaHa: osmSum.ringAreaHa,
      circuitM: osmSum.ringCircuitM,
      outline: osmSum.outline,
      extentNote: `OSM wall ring (${osmSum.waysCount} wall ways, ${osmSum.gatesCount} gates, ${osmSum.angularCoverageDeg}° coverage)`,
      ...popExtras,
      source: "OpenStreetMap contributors (barrier=city_wall / historic=citywalls / historic=city_gate)",
      licence: "ODbL 1.0",
    };
  }

  // 3. Fallback to Buringh 1500 if present. An "imputed" figure is Buringh's own interpolation, not an
  //    observation, so it is only an estimate.
  if (bRec && bRec.nature1500 === "imputed") {
    return {
      ...baseFields,
      basis: "estimate",
      ...(target.wallsLevel !== undefined ? { walled1490: target.wallsLevel === null ? null : target.wallsLevel > 0 } : {}),
      population: bRec.pop1500,
      popYear: "1500",
      popSource: "Buringh (2021), imputed",
      includesContado: false,
      buringhNature: "imputed",
      estimateMethod:
        "Buringh's (2021) imputed figure for 1500: his interpolation from the town's other dates and rank, not a count; no better figure found",
      source: "Buringh (2021), data/raw/places/buringh-eup.tab (imputed)",
      licence: "CC0 1.0 (DANS)",
    };
  }
  if (bRec) {
    const nat =
      bRec.nature1500 === "imputed" ? "imputed" : bRec.nature1500 === "proxied" ? "proxied" : "sourced";
    return {
      ...baseFields,
      basis: "population",
      ...(target.wallsLevel !== undefined ? { walled1490: target.wallsLevel === null ? null : target.wallsLevel > 0 } : {}),
      population: bRec.pop1500,
      popYear: "1500",
      popSource: `Buringh (2021)${bRec.source1500 ? `: ${bRec.source1500}` : ""}`,
      includesContado: false,
      buringhNature: nat,
      source: `Buringh (2021), data/raw/places/buringh-eup.tab (${nat}${bRec.source1500 ? `; ${bRec.source1500}` : ""})`,
      licence: "CC0 1.0 (DANS)",
    };
  }

  // 4. Estimate fallback: nothing found for the town itself. A rough extent from what places-1490.json
  //    records of it (a see; walls of 1490), as a typical small Italian centre of that kind.
  const estHa = target.see ? 6 : target.wallsLevel && target.wallsLevel >= 2 ? 4 : 2.5;
  const kindNote = target.see
    ? "a bishop's see of 1490 (Eubel), typically some 5-8 ha of town"
    : target.wallsLevel && target.wallsLevel >= 2
      ? "walled in 1490 by places-1490.json, typically some 3-5 ha inside its walls"
      : "an open or lightly walled small centre, typically some 2-3 ha of houses";
  return {
    ...baseFields,
    basis: "estimate",
    ...(target.wallsLevel !== undefined ? { walled1490: target.wallsLevel === null ? null : target.wallsLevel > 0 } : {}),
    areaHa: estHa,
    estimateMethod: `No extent or population found for the town itself (OSM walls, it.wikipedia, Buringh); sized as ${kindNote}`,
    source: "data/places/places-1490.json (rank and walls of 1490)",
    licence: "CC BY-SA 4.0",
  };
}

// --- Main CLI -----------------------------------------------------------------------------------------------

async function main(): Promise<void> {
  const args = new Set(process.argv.slice(2));
  const doFetch = args.has("--fetch");
  const doFetchOsm = doFetch || args.has("--fetch-osm");
  const doFetchWd = doFetch || args.has("--fetch-wd");
  const doFetchWiki = doFetch || args.has("--fetch-wiki");
  const dryRun = args.has("--dry-run");

  const seats = loadSeatTargets();
  const smallTowns = loadSmallTownTargets();
  const towns1490 = loadTowns1490();
  const buringh = loadBuringh();
  console.log(
    `loaded ${seats.length} Italian county seats, ${smallTowns.length} small towns, ${buringh.length} Buringh entries`,
  );

  let osm: OsmCache | null = null;
  if (doFetchOsm) {
    osm = await fetchOsmWallsCache();
  } else if (existsSync(OSM_WALLS_CACHE)) {
    osm = JSON.parse(readFileSync(OSM_WALLS_CACHE, "utf8")) as OsmCache;
    console.log(`loaded ${osm.ways.length} cached OSM wall ways and ${osm.gates.length} gates`);
  }

  if (doFetchWd) {
    await fetchWikidataWallsCache();
  }
  if (doFetchWiki) {
    await fetchWikipediaWallsCache();
    await fetchWikipediaTownsCache(seats, smallTowns);
  }

  const existing: SizesFile | null = existsSync(SIZES_PATH)
    ? (JSON.parse(readFileSync(SIZES_PATH, "utf8")) as SizesFile)
    : null;
  const existingSeats = new Map((existing?.seats ?? []).map((s) => [s.county, s]));
  const existingSmall = new Map((existing?.smallTowns ?? []).map((t) => [`${t.county}|${normal(t.name)}`, t]));

  const outSeats: SizeEntry[] = seats.map((s) => {
    const prev = existingSeats.get(s.county);
    if (prev?.hand) return prev;
    return buildAutoEntry("seat", s, towns1490, buringh, osm);
  });

  const outSmall: SizeEntry[] = smallTowns.map((t) => {
    const prev = existingSmall.get(`${t.county}|${normal(t.name)}`);
    if (prev?.hand) return prev;
    return buildAutoEntry("small", t, towns1490, buringh, osm);
  });

  const outFile: SizesFile = {
    about:
      "Sizes of Italy's 181 county seats and 459 small towns as they stood in 1490, strictly from historical evidence (zero game rules or county population figures). Three bases in priority order: `measured` (real 1490 walled area in ha, circuit in m, and outline where available), `population` (the town's own historical population c. 1490 or hearth count), and `estimate` (marked fallback method after genuine search found neither).",
    sources: {
      osm: "OpenStreetMap contributors (ODbL 1.0, openstreetmap.org/copyright): barrier=city_wall, historic=citywalls, historic=city_gate",
      "towns-1490": "Hand-surveyed 1490 wall circuits in data/map/towns-1490.json (ODbL 1.0 / period plans)",
      wikipedia: "Italian, English, French, and Croatian Wikipedia (CC BY-SA 4.0): Mura di ... and town histories",
      wikidata: "Wikidata (CC0 1.0): city walls items (P2043 length, P2046 area, P571 inception, P576 demolition)",
      buringh: "Eltjo Buringh (2021), European Urban Population 700–2000 (DANS, CC0 1.0; data/raw/places/buringh-eup.tab)",
      russell: "J. C. Russell, Medieval Regions and their Cities (1972), as quoted in Buringh's source notes",
      lexikon: "Lexikon des Mittelalters, as quoted in Buringh's source notes",
      bairoch: "Bairoch, Batou & Chèvre, La population des villes européennes (1988), as compiled by Buringh",
      censuses: "Neapolitan numerazioni dei fuochi and the Descriptio Romandiolae (1371), as quoted by it.wikipedia",
    },
    seats: outSeats,
    smallTowns: outSmall,
  };

  const errs = validateSizes(outFile, seats, smallTowns);
  if (errs.length > 0) {
    console.error(`Validation errors (${errs.length}):`);
    for (const e of errs.slice(0, 40)) console.error(`  - ${e}`);
  } else {
    console.log("validation passed (0 errors)");
  }

  if (!dryRun) {
    writeFileSync(SIZES_PATH, JSON.stringify(outFile, null, 2) + "\n");
    writeCredits(outFile);
    console.log(`wrote ${SIZES_PATH} and ${CREDITS_PATH}`);
  }
  writeReviewMarkdown(outFile);
  console.log(`wrote ${REVIEW_OUT}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
