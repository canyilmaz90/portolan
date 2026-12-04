// The places of 1490 in every county whose seat is built as a town (Italy with its islands: region.ts): besides
// the seat, its small towns and its villages, each where a real place stood, as many as the county's people and land
// hold, on land a place can stand on.
//
//   npm run places:build        (after npm run places:download, map:export and terrain:export)
//   npm run places:build -- --check   (whether the committed file is what the sources give; writes nothing)
//
// Reads GeoNames' populated places and Buringh's town sizes (data/raw/places/), the hand-kept decisions
// (data/places/places-1490.json: sees, later foundations, names of 1490, rank and size fixes, the seats' people) and
// marshes (data/places/marshes-1490.json), the content's counties (data/content/), and the land as Godot draws it
// (godot/data/map/ and godot/data/terrain/: ground.ts). Writes:
//   godot/data/map/places.bin.zst  the places (format.ts), committed;
//   godot/data/map/CREDITS.md      the sources' credits (GeoNames' CC BY 4.0 asks for it), committed;
//   build/places/places.json       every county's choice with its evidence and what was left out, for review.ts
//                                  and sheet.ts (gitignored).
// The same sources always give the same file: no randomness, ties broken by GeoNames' ids.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { zstdCompressSync, zstdDecompressSync } from "node:zlib";
import { loadContent } from "../content/load.ts";
import { ROOT } from "../map/paths.ts";
import { EVIDENCE, encode, type FileCounty, TOWN, VILLAGE, WALLS_UNKNOWN } from "./format.ts";
import { type Ground, kmPerPixel, loadGround, MAP_DIR, project, unproject } from "./ground.ts";
import { alpine, ITALY, inPolygon, inRegion } from "./region.ts";
import {
  type Candidate, choose, counts, type Evidence, hasTownEvidence, junk, normal, rank, Spacing, type Settled,
  seatPeople, type Terrain, townPeople, townRank, UNIT, villagePeople, WIDEST_GAP,
} from "./rules.ts";
import { type Gazetted, isCommuneSeat, readBuringh, readGeoNames, type Urban } from "./sources.ts";

export const HAND = join(ROOT, "data/places/places-1490.json");
export const MARSHES = join(ROOT, "data/places/marshes-1490.json");
export const SOURCES = join(ROOT, "data/places/sources.json");
export const OUT = join(MAP_DIR, "places.bin.zst");
export const REVIEW = join(ROOT, "build/places/places.json");

/** Where a place may stand (the plan's "Unsettled land"), in map pixels and metres. */
export const LIMITS = {
  /** Off the sea's and the lakes' shore, and off a river's water as drawn. */
  shore: 0.6 * UNIT,
  river: 0.3 * UNIT,
  /** The share of a coarse river's drawn bends a village keeps off; a town, which lays its own streets about the
   * river as the seats do, keeps off only its water's own reach. */
  villageBends: 0.5,
  /** Year-round villages up to these heights, towns lower. */
  villageHighAlps: 1900,
  villageHighApennines: 1450,
  townHigh: 1200,
  /** Slope, in metres a map pixel (crates/mapmesh's Ground::grade). */
  villageSteep: 700,
  townSteep: 450,
  /** Dense wood high up or on a slope stays unsettled; today's woods lower down are 1490's remnants, and farmed. */
  forestTrees: 0.7,
  forestHigh: 600,
  forestSteep: 300,
  /** How far (map pixels) a place may be moved onto land it can stand on: the gazetteer's point, the coarse county
   * image and the river's drawn course all err by this much. */
  nudge: 0.6,
};

interface Hand {
  sees: { name: string; at: [number, number]; source: string; note?: string }[];
  later: { name: string; at?: [number, number]; county?: string; founded: string; source: string; note?: string }[];
  names: { name: string; at?: [number, number]; county?: string; as: string; source: string; note?: string }[];
  fixes: { name: string; at?: [number, number]; county?: string; rank?: "town" | "village" | "drop"; pop?: number; source: string; note?: string }[];
  seats: { county: string; pop: number; source: string; note?: string }[];
  /** A county's count of towns where the rule's is wrong for its land (Sardinia's and Corsica's villages). */
  counties: { county: string; towns: number; source: string; note?: string }[];
  /** Each small town's 1490 fortifications from historical evidence (0..3, or null for "none found yet"). */
  walls?: { name: string; at?: [number, number]; county?: string; walls: 0 | 1 | 2 | 3 | null; wallsSource: string; note?: string; hand?: boolean }[];
}
interface Marsh {
  name: string;
  kind: string;
  source: string;
  ring: [number, number][];
}

export type Why = "county" | "water" | "river" | "marsh" | "high" | "steep" | "forest";

/** What keeps a place of `kind` off a point, or null if it may stand there. */
export function unsettled(
  ground: Ground,
  marshes: Marsh[],
  county: number,
  x: number,
  y: number,
  kind: "town" | "village",
  commune = false,
): Why | null {
  if (ground.county(x, y) !== county) return "county";
  if (ground.shore(x, y) < LIMITS.shore) return "water";
  // A town lays its streets about its river as the seats do: it keeps off only the water's own width.
  if (kind === "town" ? ground.river(x, y, 1, 0, 0) < LIMITS.river : ground.river(x, y, 1, LIMITS.villageBends) < LIMITS.river) return "river";
  const lonLat = unproject(x, y);
  if (marshes.some((m) => inPolygon(lonLat, m.ring))) return "marsh";
  const h = ground.height(x, y);
  const high = kind === "town" ? LIMITS.townHigh : alpine(lonLat) ? LIMITS.villageHighAlps : LIMITS.villageHighApennines;
  if (h > high) return "high";
  const g = ground.grade(x, y);
  if (g > (kind === "town" ? LIMITS.townSteep : LIMITS.villageSteep)) return "steep";
  // A commune's centre was its own clearing in 1490, whatever the woods about it are today.
  if (!commune && ground.trees(x, y) >= LIMITS.forestTrees && (h > LIMITS.forestHigh || g > LIMITS.forestSteep)) return "forest";
  return null;
}

/** The nearest point within LIMITS.nudge where a place may stand, rings outward, or null. `bound` places (sees and
 * hand-kept towns, which stood there) need only their county's dry land. */
function settle(ground: Ground, marshes: Marsh[], county: number, x: number, y: number, kind: "town" | "village", bound: boolean, commune: boolean) {
  const test = (px: number, py: number): Why | null => {
    if (!bound) return unsettled(ground, marshes, county, px, py, kind, commune);
    if (ground.county(px, py) !== county) return "county";
    if (ground.shore(px, py) < LIMITS.shore) return "water";
    if (ground.river(px, py, 1, 0, 0) < LIMITS.river) return "river";
    return null;
  };
  const first = test(x, y);
  if (first === null) return { x, y, moved: false, why: null };
  // A marsh, height or forest a step away is the same marsh, height or forest: only water, rivers, slopes and the
  // county's edge are worth a step.
  if (first === "marsh" || first === "high" || first === "forest") return { x, y, moved: false, why: first };
  const reachNudge = bound && (first === "county" || first === "water") ? 1.2 : LIMITS.nudge;
  for (let r = 0.1; r <= reachNudge + 1e-9; r += 0.1) {
    const steps = Math.max(8, Math.round(r * 40));
    for (let k = 0; k < steps; k++) {
      const a = (2 * Math.PI * k) / steps;
      const px = x + r * Math.cos(a);
      const py = y + r * Math.sin(a);
      if (test(px, py) === null) return { x: px, y: py, moved: true, why: null };
    }
  }
  return { x, y, moved: false, why: first };
}

const kmBetween = (a: [number, number], b: [number, number]): number => {
  const lat = (a[1] + b[1]) / 2;
  return Math.hypot((a[0] - b[0]) * 111.32 * Math.cos((lat * Math.PI) / 180), (a[1] - b[1]) * 110.57);
};

export interface Source {
  /** GeoNames' id, or a negative number for a place Buringh or the hand file sets where GeoNames has none. */
  id: number;
  name: string;
  /** Its other names, for matching only. */
  other: string[];
  lonLat: [number, number];
  commune: boolean;
  modern: number;
  buringh?: Urban;
  see?: string;
  hand?: { rank?: "town" | "village" | "drop"; pop?: number; source: string; note?: string };
  later?: string;
  as?: string;
  walls?: number;
  wallsSource?: string;
}

export interface ChosenPlace {
  name: string;
  lonLat: [number, number];
  x: number;
  y: number;
  pop: number;
  evidence: number;
  walls: number;
  wallsSource?: string;
  why: string;
  geonames: number;
}
export interface CountyReview {
  id: string;
  name: string;
  number: number;
  terrain: Terrain;
  pop: number;
  seatPop: number;
  seatSource: string;
  areaKm2: number;
  openKm2: number;
  want: { towns: number; villages: number };
  towns: ChosenPlace[];
  villages: ChosenPlace[];
  /** The next best towns left out, and why. */
  passed: { name: string; rank: number; why: string; evidence: string }[];
  dropped: Record<string, number>;
}

const evidenceText = (s: Source): string =>
  [
    s.buringh && s.buringh.pop1500 > 0 ? `Buringh ${s.buringh.pop1500}${s.buringh.nature ? ` (${s.buringh.nature})` : ""}` : "",
    s.see ? `see${s.see ? `: ${s.see}` : ""}` : "",
    s.hand ? `hand ${s.hand.rank ?? ""}${s.hand.pop ? ` ${s.hand.pop}` : ""} (${s.hand.source})` : "",
    s.commune ? "commune" : "",
    s.modern > 0 ? `today ${s.modern}` : "",
  ]
    .filter(Boolean)
    .join("; ");

async function main(): Promise<void> {
  const content = loadContent();
  const table = JSON.parse(readFileSync(join(MAP_DIR, "counties.json"), "utf8")) as { counties: { id: string }[] };
  const numberOf = new Map(table.counties.map((c, i) => [c.id, i + 1]));
  const hand = JSON.parse(readFileSync(HAND, "utf8")) as Hand;
  const marshes = (JSON.parse(readFileSync(MARSHES, "utf8")) as { marshes: Marsh[] }).marshes;

  const region = content.countyIds.filter((id) => inRegion(content.counties[id]!.seat));
  const byNumber = new Map(region.map((id) => [numberOf.get(id)!, id]));
  const lons = ITALY.flat().map((p) => p[0]);
  const lats = ITALY.flat().map((p) => p[1]);
  const bounds: [number, number, number, number] = [Math.min(...lons) - 1, Math.min(...lats) - 0.5, Math.max(...lons) + 1, Math.max(...lats) + 1];
  const [bx0, by0] = project(bounds[0], bounds[3]);
  const [bx1, by1] = project(bounds[2], bounds[1]);
  const ground = await loadGround({ x0: Math.floor(bx0), y0: Math.floor(by0), x1: Math.ceil(bx1), y1: Math.ceil(by1) });
  // The county at a point; a point the coarse county image puts in the water (a harbor town's, on the shore) takes
  // the nearest county's land within a pixel and a half.
  const countyAt = (lonLat: [number, number]): string | undefined => {
    const [x, y] = project(...lonLat);
    const here = ground.county(x, y);
    if (here !== 0) return byNumber.get(here);
    for (let r = 0.25; r <= 1.5; r += 0.25) {
      for (let k = 0; k < 16; k++) {
        const n = ground.county(x + r * Math.cos((k * Math.PI) / 8), y + r * Math.sin((k * Math.PI) / 8));
        if (n !== 0) return byNumber.get(n);
      }
    }
    return undefined;
  };

  // --- The gazetteer, cleaned, by county ------------------------------------------------------------------------
  const warnings: string[] = [];
  const gazetted = readGeoNames(bounds);
  const sources = new Map<string, Source[]>();
  let junked = 0;
  for (const g of gazetted) {
    const commune = isCommuneSeat(g);
    if (junk(g.name, commune, g.country)) {
      junked++;
      continue;
    }
    const county = countyAt([g.lon, g.lat]);
    if (!county) continue;
    const list = sources.get(county) ?? [];
    list.push({ id: g.id, name: g.name, other: g.other, lonLat: [g.lon, g.lat], commune, modern: g.pop });
    sources.set(county, list);
  }
  // One place under one name: a commune's seat and a locality of its name within 5 km are one place.
  for (const [county, list] of sources) {
    const kept: Source[] = [];
    const better = (a: Source, b: Source) => Number(b.commune) - Number(a.commune) || b.modern - a.modern || a.id - b.id;
    for (const s of [...list].sort(better)) {
      const n = normal(s.name);
      if (kept.some((k) => normal(k.name) === n && kmBetween(k.lonLat, s.lonLat) < 5)) continue;
      kept.push(s);
    }
    sources.set(county, kept.sort((a, b) => a.id - b.id));
  }

  // Find a named place near `at`: the same name (or one starting with it: "Acqui" in "Acqui Terme") within `km`.
  let placed = 0;
  const find = (name: string, at: [number, number], km = 12, names: string[] = []): Source | undefined => {
    const want = [name, ...names].map(normal);
    let best: Source | undefined;
    let bestScore = Infinity;
    // A place near a county's edge or on the shore may lie in the next county, or its point in the water.
    const pools = [...sources.values()].filter((list) => list.some((s) => Math.abs(s.lonLat[1] - at[1]) < km / 100 && kmBetween(s.lonLat, at) < km));
    for (const list of pools) {
      for (const s of list) {
        const d = kmBetween(s.lonLat, at);
        if (d > km) continue;
        const n = normal(s.name);
        const exact = want.includes(n) || s.other.some((o) => want.includes(normal(o)));
        // "Acqui" for "Acqui Terme": only a commune's seat, so "Milano" never finds "Milano Fiori".
        const starts = s.commune && want.some((w) => n.startsWith(`${w} `) || w.startsWith(`${n} `));
        if (!exact && !starts) continue;
        const score = d + (exact ? 0 : 3) - (s.commune ? 1 : 0);
        if (score < bestScore) {
          bestScore = score;
          best = s;
        }
      }
    }
    return best;
  };
  const addPlaced = (name: string, at: [number, number]): Source | undefined => {
    const county = countyAt(at);
    if (!county) return undefined;
    const s: Source = { id: -(++placed), name, other: [], lonLat: at, commune: false, modern: 0 };
    sources.get(county)?.push(s);
    return s;
  };

  // --- Buringh's towns ---------------------------------------------------------------------------------------------
  const urban = readBuringh(bounds).filter((u) => u.pop1500 > 0 && countyAt([u.lon, u.lat]));
  const seatBuringh = new Map<string, Urban>();
  for (const u of urban) {
    // The seat's own figure: Buringh's town within 5 km of the seat.
    const county = countyAt([u.lon, u.lat])!;
    const seat = content.counties[county]!.seat;
    const d = kmBetween(seat, [u.lon, u.lat]);
    if (d < 5 && (!seatBuringh.has(county) || d < kmBetween(seat, [seatBuringh.get(county)!.lon, seatBuringh.get(county)!.lat]))) {
      seatBuringh.set(county, u);
      continue;
    }
    const s = find(u.name, [u.lon, u.lat], 6, u.other) ?? addPlaced(u.name, [u.lon, u.lat]);
    if (s) s.buringh = u;
  }
  // A town Buringh counts as the seat's is not a town of its own.
  for (const [county, u] of seatBuringh) {
    const s = find(u.name, [u.lon, u.lat], 6, u.other);
    if (s && kmBetween(s.lonLat, content.counties[county]!.seat) < 5) delete s.buringh;
  }

  // --- The hand file -------------------------------------------------------------------------------------------
  const outside: string[] = [];
  for (const see of hand.sees) {
    const s = find(see.name, see.at) ?? addPlaced(see.name, see.at);
    if (s) s.see = see.note ?? "a see in 1490";
    else outside.push(see.name);
  }
  // Sees beyond the region (the Marche's coast, Istria, the islands the map leaves out) wait for it to grow.
  if (outside.length > 0) console.log(`${outside.length} sees lie beyond the region's counties: ${outside.join(", ")}`);
  // A hand entry finds its place by `at` (near enough), or by name among its `county`'s places.
  const inCounty = (name: string, county: string): Source | undefined => {
    const n = normal(name);
    const list = sources.get(county) ?? [];
    return (
      list.find((s) => normal(s.name) === n) ??
      list.find((s) => s.as !== undefined && normal(s.as) === n) ??
      list.find((s) => s.other.some((o) => normal(o) === n))
    );
  };
  const locate = (e: { name: string; at?: [number, number]; county?: string }): Source | undefined =>
    e.county ? inCounty(e.name, e.county) : e.at ? find(e.name, e.at) : undefined;
  for (const l of hand.later) {
    const s = locate(l);
    if (s) s.later = `founded ${l.founded}: ${l.source}`;
  }
  for (const n of hand.names) {
    const s = locate(n);
    if (s) s.as = n.as;
    else warnings.push(`name ${n.name} -> ${n.as}: not found`);
  }
  for (const f of hand.fixes) {
    let s = locate(f);
    if (!s && f.at && f.rank === "town") s = addPlaced(f.name, f.at);
    if (s) s.hand = { ...(f.rank ? { rank: f.rank } : {}), ...(f.pop ? { pop: f.pop } : {}), source: f.source, ...(f.note ? { note: f.note } : {}) };
    else warnings.push(`fix ${f.name}${f.county ? ` in ${f.county}` : ""}: not found`);
  }
  for (const w of hand.walls ?? []) {
    const s = locate(w);
    if (s) {
      s.walls = w.walls === null ? WALLS_UNKNOWN : w.walls;
      s.wallsSource = w.wallsSource;
    } else {
      warnings.push(`walls ${w.name}${w.county ? ` in ${w.county}` : ""}: not found`);
    }
  }
  const seatFix = new Map(hand.seats.map((s) => [s.county, s]));

  // --- Each county: its seat, its land, how many towns and villages ---------------------------------------------
  const settled = new Spacing<Settled>(WIDEST_GAP / 2);
  const reviews: CountyReview[] = [];
  const work: { county: string; review: CountyReview; cands: (Candidate & { s: Source; moved: boolean })[] }[] = [];
  for (const id of region) {
    const c = content.counties[id]!;
    const number = numberOf.get(id)!;
    const terrain = ((c as { terrain?: string }).terrain ?? "hills") as Terrain;
    const fix = seatFix.get(id);
    const bur = seatBuringh.get(id);
    const seatPop = fix ? fix.pop : seatPeople(c.pop, bur?.pop1500);
    const seatSource = fix ? `hand (${fix.source})` : bur ? `Buringh ${bur.name} ${bur.pop1500}` : "0.18 of the county, at most 8,000";
    const [sx, sy] = project(...c.seat);
    settled.add({ x: sx, y: sy, kind: "seat", pop: seatPop });

    // The county's land, sampled every half pixel over its box: all of it, and what may be settled.
    let area = 0;
    let open = 0;
    const cx = Math.floor(sx);
    const cy = Math.floor(sy);
    // Every pixel of the county's number within a wide box about its seat.
    const pixels: [number, number][] = [];
    const R = 80;
    for (let y = cy - R; y <= cy + R; y++) for (let x = cx - R; x <= cx + R; x++) if (ground.county(x + 0.5, y + 0.5) === number) pixels.push([x, y]);
    for (const [x, y] of pixels) {
      const [kx, ky] = kmPerPixel(unproject(x + 0.5, y + 0.5)[1]);
      for (const [ox, oy] of [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] as const) {
        const a = (kx * ky) / 4;
        if (ground.county(x + ox, y + oy) !== number) continue;
        area += a;
        if (unsettled(ground, marshes, number, x + ox, y + oy, "village") === null) open += a;
      }
    }
    const n = counts(c.pop, seatPop, terrain);
    const countyCap = hand.counties.find((h) => h.county === id);
    const cands: (Candidate & { s: Source; moved: boolean })[] = [];
    const dropped: Record<string, number> = {};
    for (const s of sources.get(id) ?? []) {
      const drop = (why: string) => (dropped[why] = (dropped[why] ?? 0) + 1);
      if (s.later) {
        drop("later");
        continue;
      }
      if (s.hand?.rank === "drop") {
        drop("hand");
        continue;
      }
      const [x, y] = project(...s.lonLat);
      // The seat itself: at its point, or under its county's name nearby ("Bassano del Grappa" for Bassano).
      const nName = normal(s.name);
      const named = normal(c.name);
      const isSeat = nName === named || nName.startsWith(`${named} `) || s.other.some((o) => normal(o) === named);
      if ((Math.hypot(x - sx, y - sy) < 0.3 || (isSeat && kmBetween(s.lonLat, c.seat) < 8)) && !s.hand) {
        drop("seat");
        continue;
      }
      const evidence: Evidence = {
        buringh: s.buringh?.pop1500 ?? 0,
        see: !!s.see,
        ...(s.hand?.rank === "town" || s.hand?.rank === "village" ? { hand: s.hand.rank } : {}),
        ...(s.hand?.pop ? { handPop: s.hand.pop } : {}),
        commune: s.commune,
        modern: s.modern,
      };
      cands.push({ key: String(s.id).padStart(10, "0"), x, y, evidence, s, moved: false });
    }
    const evidenced = cands.filter((cand) => hasTownEvidence(cand.evidence)).length;
    const wantTowns = countyCap ? Math.min(countyCap.towns, evidenced) : evidenced;
    const review: CountyReview = {
      id, name: c.name, number, terrain, pop: c.pop, seatPop, seatSource, areaKm2: Math.round(area), openKm2: Math.round(open),
      want: { towns: wantTowns, villages: n.villages }, towns: [], villages: [], passed: [], dropped,
    };
    reviews.push(review);
    work.push({ county: id, review, cands });
  }

  // --- Towns, county by county, then villages: towns keep their gaps from every seat and town ------------------
  const passedWhy = new Map<string, string>();
  const out = new Map<string, FileCounty>();
  const townPopOf = (c: Candidate & { s: Source }) => c.s.hand?.pop ?? c.s.buringh?.pop1500 ?? 2000;
  const bound = (s: Source) => !!s.see || s.hand?.rank === "town" || (s.buringh?.pop1500 ?? 0) > 0;
  const laterAt = hand.later.filter((l) => l.at).map((l) => project(...l.at!));
  const standing = (w: (typeof work)[number], kind: "town" | "village") => {
    const ok: typeof w.cands = [];
    for (const c of w.cands) {
      const at = settle(ground, marshes, w.review.number, c.x, c.y, kind, kind === "town" && bound(c.s), c.s.commune);
      if (at.why) {
        if (kind === "village") w.review.dropped[at.why] = (w.review.dropped[at.why] ?? 0) + 1;
        else passedWhy.set(c.key, at.why);
        continue;
      }
      if (kind === "village" && laterAt.some(([lx, ly]) => Math.hypot(at.x - lx, at.y - ly) < 0.15)) {
        w.review.dropped.later = (w.review.dropped.later ?? 0) + 1;
        continue;
      }
      ok.push({ ...c, x: at.x, y: at.y, moved: at.moved });
    }
    return ok;
  };
  // Towns over the whole region at once, then villages: only evidenced towns, kept off each other so none touch.
  const wanted = new Map(work.map((w) => [w.county, w]));
  const townCands = work.flatMap((w) => standing(w, "town").map((c) => ({ ...c, county: w.county })));
  const allTowns = choose(townCands, (c) => townRank(c.evidence), (g) => wanted.get(g)!.review.want.towns, (c) => c.county, "town", townPopOf, settled);
  const chosenTowns = new Map<string, Set<string>>(work.map((w) => [w.county, new Set<string>()]));
  for (const t of allTowns) chosenTowns.get(t.county)!.add(t.key);
  for (const w of work) {
    const towns = allTowns.filter((t) => t.county === w.county);
    const pops = townPeople(towns.map((t) => t.s.hand?.pop ?? t.s.buringh?.pop1500 ?? 0), counts(w.review.pop, w.review.seatPop, w.review.terrain).townPeople);
    w.review.towns = towns.map((t, i) => ({
      name: t.s.as ?? t.s.name,
      lonLat: unproject(t.x, t.y),
      x: t.x,
      y: t.y,
      pop: pops[i]!,
      evidence:
        (t.s.buringh ? EVIDENCE.buringh : 0) | (t.s.see ? EVIDENCE.see : 0) | (t.s.hand || t.s.as ? EVIDENCE.hand : 0) |
        (t.s.commune ? EVIDENCE.commune : 0) | (t.s.id < 0 ? EVIDENCE.placed : 0) | (t.moved ? EVIDENCE.moved : 0),
      walls: t.s.walls ?? WALLS_UNKNOWN,
      ...(t.s.wallsSource ? { wallsSource: t.s.wallsSource } : {}),
      why: evidenceText(t.s),
      geonames: t.s.id,
    }));
    // The best of those passed over, for the review.
    const taken = chosenTowns.get(w.county)!;
    w.review.passed = w.cands
      .filter((c) => !taken.has(c.key) && townRank(c.evidence) > -Infinity)
      .sort((a, b) => townRank(b.evidence) - townRank(a.evidence) || (a.key < b.key ? -1 : 1))
      .slice(0, 6)
      .map((c) => ({ name: c.s.as ?? c.s.name, rank: Math.round(townRank(c.evidence) * 10) / 10, why: passedWhy.get(c.key) ?? "spacing or count", evidence: evidenceText(c.s) }));
  }
  const villageCands = work.flatMap((w) => {
    const taken = chosenTowns.get(w.county)!;
    return standing({ ...w, cands: w.cands.filter((c) => !taken.has(c.key)) }, "village").map((c) => ({ ...c, county: w.county }));
  });
  const allVillages = choose(villageCands, (c) => rank(c.evidence), (g) => wanted.get(g)!.review.want.villages, (c) => c.county, "village", () => 0, settled);
  for (const w of work) {
    const villages = allVillages.filter((v) => v.county === w.county);
    const weights = villages.map((v) => Math.log10(Math.max(30, v.s.modern)) + (v.s.commune ? 0.5 : 0));
    const pops = villagePeople(weights, counts(w.review.pop, w.review.seatPop, w.review.terrain).villagePeople, w.review.terrain);
    w.review.villages = villages.map((v, i) => ({
      name: v.s.name,
      lonLat: unproject(v.x, v.y),
      x: v.x,
      y: v.y,
      pop: pops[i]!,
      evidence: (v.s.commune ? EVIDENCE.commune : 0) | (v.moved ? EVIDENCE.moved : 0) | (v.s.id < 0 ? EVIDENCE.placed : 0),
      walls: WALLS_UNKNOWN,
      why: evidenceText(v.s),
      geonames: v.s.id,
    }));
    out.set(w.county, {
      number: w.review.number,
      seatPop: w.review.seatPop,
      places: [
        ...w.review.towns.map((t) => ({ x: t.x, y: t.y, pop: t.pop, county: w.review.number, kind: TOWN as typeof TOWN, evidence: t.evidence, walls: t.walls, name: t.name })),
        ...w.review.villages.map((v) => ({ x: v.x, y: v.y, pop: v.pop, county: w.review.number, kind: VILLAGE as typeof VILLAGE, evidence: v.evidence, walls: v.walls, name: "" })),
      ],
    });
  }

  // --- Write --------------------------------------------------------------------------------------------------
  const files = [...out.values()].sort((a, b) => a.number - b.number);
  const bin = encode(files);
  // --check: only say whether the committed file is what these sources give (places.test.ts).
  if (process.argv.includes("--check")) {
    const same = existsSync(OUT) && Buffer.compare(zstdDecompressSync(readFileSync(OUT)), bin) === 0;
    console.log(same ? "places.bin.zst is up to date" : "places.bin.zst is out of date: run npm run places:build");
    process.exit(same ? 0 : 1);
  }
  writeFileSync(OUT, zstdCompressSync(bin));
  mkdirSync(join(ROOT, "build/places"), { recursive: true });
  writeFileSync(REVIEW, JSON.stringify({ counties: reviews, warnings }, null, 1));
  writeCredits();
  const towns = reviews.reduce((a, r) => a + r.towns.length, 0);
  const villages = reviews.reduce((a, r) => a + r.villages.length, 0);
  for (const w of warnings) console.warn(`warning: ${w}`);
  console.log(
    `places: ${reviews.length} counties, ${towns} towns (wanted ${reviews.reduce((a, r) => a + r.want.towns, 0)}), ` +
      `${villages} villages (wanted ${reviews.reduce((a, r) => a + r.want.villages, 0)}); ${junked} gazetteer names dropped as junk; ` +
      `${(bin.length / 1e3).toFixed(0)} kB, ${(zstdCompressSync(bin).length / 1e3).toFixed(0)} kB zstd`,
  );
}

const LICENSES: Record<string, string> = {
  "CC BY 4.0": "https://creativecommons.org/licenses/by/4.0/",
  "CC BY-SA 4.0": "https://creativecommons.org/licenses/by-sa/4.0/",
  CC0: "https://creativecommons.org/publicdomain/zero/1.0/",
};

/** godot/data/map/CREDITS.md from data/places/sources.json. */
function writeCredits(): void {
  const list = JSON.parse(readFileSync(SOURCES, "utf8")) as { name: string; title: string; page: string; author: string; license: string; use: string }[];
  const lines = [
    "# Credits",
    "",
    "The places of 1490 (`places.bin.zst`), made by `npm run places:build` from:",
    "",
    ...list.map((s) => `- ${s.title}: [${s.author}](${s.page}), ${LICENSES[s.license] ? `[${s.license}](${LICENSES[s.license]})` : s.license}; ${s.use}`),
    "",
    "GeoNames' places are filtered (modern and non-settlement names left out), matched to the counties, moved up to two",
    "kilometres off water and slopes, and ranked; the positions and names in `places.bin.zst` are derived from them.",
    "",
    "and from the hand-kept decisions in `data/places/places-1490.json` (Eubel's sees of 1490, later foundations, names",
    "of 1490, ranks, sizes and per-town fortifications of 1490, each with its source) and `data/places/marshes-1490.json`.",
    "",
  ];
  writeFileSync(join(MAP_DIR, "CREDITS.md"), lines.join("\n"));
}

// Run only as the script, not when review.ts or sheet.ts import its types and paths.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
