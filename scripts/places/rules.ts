// The rules that choose a county's places of 1490, as pure functions over plain data (tested in places.test.ts):
// how many towns and villages a county holds, how big each is, how far apart they stand, and how a place ranks
// from its historical evidence:
//
// - The seat holds its real people of 1490: Buringh's figure for 1500, or else min(0.18 P, 8,000). The rest of the
//   county's people, R, live in its towns (a quarter), its villages (some 70%) and its farmsteads (the rest).
// - Towns come only from historical evidence of a real town in 1490 (Buringh's 1500 figure, a bishop's see in Eubel,
//   or a hand-attested walled town, terra murata or market borgo in places-1490.json), never from filling an area
//   quota or promoting a bare modern comune. A county with few real towns keeps few.
// - Villages: floor(0.7 R / v), v the people of a village by the land (450, 300, 350, 220), as many as fit.
// - Gaps, in the towns' layout units (crates/mapmesh's city: 0.37 map pixels a unit): two towns' drawn edges never
//   touch (built(a) + built(b) + TOWN_GAP); villages stand 2.4 apart; a village stands its town's built radius and 1.2 off it.

export type Terrain = "plains" | "hills" | "plateau" | "mountains";

/** Map pixels a layout unit (crates/bridge's CITY_SCALE). */
export const UNIT = 0.37;

/** A town's half size in layout units (crates/mapmesh's city::town_half). */
export const townHalf = (pop: number): number => Math.min(3.4, Math.max(1.3, 0.36 * Math.sqrt(pop / 1000)));
/** The circle a town lays its own streets in, in layout units (crates/mapmesh's roads::reach). */
export const reach = (pop: number): number => 1.5 * townHalf(pop) + 0.9;
/** How far a town is built out from its middle, borghi and outskirts with it: about 1.2 units for a small town. */
export const built = (pop: number): number => 0.92 * townHalf(pop);

export const VILLAGE_PEOPLE: Record<Terrain, number> = { plains: 450, hills: 300, plateau: 350, mountains: 220 };
/** Clear ground (layout units) between two towns' drawn edges (walls and borghi), so drawn towns never touch. */
export const TOWN_GAP = 0.6;
/** Two villages' middles, in layout units. */
export const VILLAGE_GAP = 2.4;
/** A village from a town's built edge, in layout units. */
export const VILLAGE_OFF_TOWN = 1.2;
/** A town's people when no source gives them: its share of the towns' people by rank, held between these. */
export const TOWN_LEAST = 1000;
/** No town without a source is given more than this: Buringh counts the towns of a few thousand, so one he leaves
 * out was most likely smaller. */
export const TOWN_MOST = 4000;
export const VILLAGE_LEAST = 100;
export const VILLAGE_MOST = 1500;

/** The seat's people in 1490: Buringh's 1500 figure, or else a share of the county's people. */
export const seatPeople = (countyPop: number, buringh: number | undefined): number =>
  buringh && buringh > 0 ? buringh : Math.round(Math.min(0.18 * countyPop, 8000));

export interface Counts {
  villages: number;
  /** People left to the towns and to the villages. */
  townPeople: number;
  villagePeople: number;
}

/** The least share of a county's people left to its country, when the content's county is smaller than its city
 * of 1500 (Genoa 55,700 against Buringh's 58,000; Naples 123,000 against 125,000): the land about a great city was
 * never empty. */
export const COUNTRY_LEAST = 0.35;

/** How many villages and how many people a county of `pop` people on `terrain` leaves outside its seat. Town counts
 * come from historical evidence, never from area. */
export function counts(pop: number, seat: number, terrain: Terrain): Counts {
  const rest = Math.max(pop - seat, COUNTRY_LEAST * pop, 0);
  const villages = Math.max(0, Math.floor((0.7 * rest) / VILLAGE_PEOPLE[terrain]));
  return { villages, townPeople: 0.25 * rest, villagePeople: 0.7 * rest };
}

/** The towns' people: those with a source keep it; the others share what is left of `total` by rank (Zipf), held
 * between TOWN_LEAST and TOWN_MOST. `known` is each town's sourced people or 0, in rank order. */
export function townPeople(known: number[], total: number): number[] {
  const left = Math.max(0, total - known.reduce((a, b) => a + b, 0));
  const ranks = known.map((k, i) => (k > 0 ? 0 : i + 1));
  const harmonic = ranks.reduce((a, r) => a + (r > 0 ? 1 / r : 0), 0);
  return known.map((k, i) =>
    k > 0 ? k : Math.round(Math.min(TOWN_MOST, Math.max(TOWN_LEAST, harmonic > 0 ? (left * (1 / ranks[i]!)) / harmonic : TOWN_LEAST))),
  );
}

/** The villages' people: `total` shared by weight (a village that is bigger today was likely bigger then), each
 * held between VILLAGE_LEAST and VILLAGE_MOST, and none above twice the terrain's usual village. */
export function villagePeople(weights: number[], total: number, terrain: Terrain): number[] {
  if (weights.length === 0) return [];
  const usual = Math.min(total / weights.length, 2 * VILLAGE_PEOPLE[terrain]);
  const mean = weights.reduce((a, b) => a + b, 0) / weights.length;
  return weights.map((w) => Math.round(Math.min(VILLAGE_MOST, Math.max(VILLAGE_LEAST, (usual * w) / mean))));
}

/** Words that mark a modern place or no settlement at all: stations, beaches, huts, quarters, estates, regions. */
const JUNK = [
  /\bstazione\b/i, /\bscalo\b/i, /\blido\b/i, /^marina di\b/i, /\bvillaggio\b/i, /^zona\b/i, /\blocalit[àa]\b/i, /\brifugio\b/i,
  /\bbaita\b/i, /^malga\b/i, /^alpe\b/i, /\bcolonia\b/i, /\baeroporto\b/i, /\bquartiere\b/i, /\brione\b/i, /\bresidence\b/i,
  /\bcamping\b/i, /\bindustriale\b/i, /\bproduttiva\b/i, /\bartigianale\b/i, /\bcentro commerciale\b/i, /\bresidenziale\b/i,
  /\bcase sparse\b/i, /\bnucleo\b/i, /\bstation\b/i, /\bgare\b/i, /\bplage\b/i, /\bport de\b/i, /\(.*\)/, /\bcantoniera\b/i,
  /^marina\b/i, /(?<!santa )\bmarina$/i, /\bcondominio\b/i, /\bpineta\b/i, /\bnuovo centro\b/i, /\bparco\b/i, /\btermin[ae]l\b/i, /\bcolonie\b/i,
];
/** Names of single farms: real, but farmsteads, not villages (the country's own farms stand for them). */
const FARM = [/^cascin[ae]\b/i, /^podere\b/i, /^masseria\b/i, /^tenuta\b/i, /^fattoria\b/i, /^casa\b/i, /^case\b/i, /^casale\b/i, /^mulino\b/i, /^molino\b/i, /^villa\b/i];

/** Whether a gazetteer name is no place of 1490 by its words alone; `commune` keeps a commune seat's farm-like
 * name ("Casale Monferrato", "Villa Santina"). */
export function junk(name: string, commune: boolean, country = "IT"): boolean {
  if (JUNK.some((re) => re.test(name))) return true;
  if (commune) return false;
  // In Italy a locality named with a hyphen or a slash is a frazione filed under its comune's name ("Casalbordino-
  // Miracoli") or two places run together: a part of a place, not a place.
  if (country === "IT" && /[-/]/.test(name)) return true;
  return FARM.some((re) => re.test(name));
}

/** A name for matching: lower case, no accents, apostrophes or punctuation, saints' names spelled one way. */
export function normal(name: string): string {
  return name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/\bs\.\s*/g, "san ")
    .replace(/['’`]/g, " ")
    .replace(/[^a-z0-9 ]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export interface Evidence {
  /** Buringh's people in 1500 (0: none, or under a thousand). */
  buringh: number;
  /** A bishop's see in 1490 (Eubel). */
  see: boolean;
  /** A hand decision: "town" or "village" forced, with its source, and the people it gives. */
  hand?: "town" | "village";
  handPop?: number;
  /** A commune's seat today (GeoNames PPLA3 in Italy). */
  commune: boolean;
  /** Today's people (GeoNames), the weakest sign. */
  modern: number;
}

/** A place's historical rank, highest first: Buringh's people, a see, a hand mark, a commune's seat, and today's
 * people last and damped. A hand "town" ranks as a town of Buringh's of its people (2,000 if none is given); a
 * hand "village" never ranks as a town. Only a place with historical evidence of being a town in 1490 (Buringh,
 * a bishop's see, or a hand-attested town) ranks as a town; a modern comune without such evidence can be a village,
 * never a town. */
export function rank(e: Evidence): number {
  let r = 0;
  if (e.buringh > 0) r += 10 + Math.log10(e.buringh);
  if (e.see) r += 6;
  if (e.hand === "town") r += 10 + Math.log10(e.handPop ?? 2000);
  if (e.commune) r += 2;
  r += 0.4 * Math.log10(Math.max(10, e.modern));
  return r;
}
/** Whether a place has historical evidence of being a town in 1490 (never a bare modern comune). */
export const hasTownEvidence = (e: Evidence): boolean =>
  e.hand !== "village" && (e.buringh > 0 || e.see || e.hand === "town");
export const townRank = (e: Evidence): number => (hasTownEvidence(e) ? rank(e) : -Infinity);

export interface Placed {
  x: number;
  y: number;
}

/** A grid of points for the nearest-neighbour checks of the gaps (map pixels). */
export class Spacing<T extends Placed> {
  private readonly cells = new Map<string, T[]>();
  private readonly cell: number;
  constructor(cell: number) {
    this.cell = cell;
  }
  private key(cx: number, cy: number): string {
    return `${cx},${cy}`;
  }
  add(p: T): void {
    const k = this.key(Math.floor(p.x / this.cell), Math.floor(p.y / this.cell));
    const list = this.cells.get(k);
    if (list) list.push(p);
    else this.cells.set(k, [p]);
  }
  /** Whether any point within `radius` fails `ok` (called with the point and the distance to it). */
  clash(x: number, y: number, radius: number, ok: (p: T, d: number) => boolean): boolean {
    const r = Math.ceil(radius / this.cell);
    const cx = Math.floor(x / this.cell);
    const cy = Math.floor(y / this.cell);
    for (let j = cy - r; j <= cy + r; j++) {
      for (let i = cx - r; i <= cx + r; i++) {
        for (const p of this.cells.get(this.key(i, j)) ?? []) {
          const d = Math.hypot(p.x - x, p.y - y);
          if (d < radius && !ok(p, d)) return true;
        }
      }
    }
    return false;
  }
}

export interface Settled extends Placed {
  kind: "seat" | "town" | "village";
  pop: number;
}

/** The least distance (map pixels) between two settled places: drawn towns never touch (built + built + TOWN_GAP);
 * villages keep their own gaps off towns and each other. */
export function gap(a: Pick<Settled, "kind" | "pop">, b: Pick<Settled, "kind" | "pop">): number {
  if (a.kind === "village" && b.kind === "village") return VILLAGE_GAP * UNIT;
  if (a.kind === "village") return (built(b.pop) + VILLAGE_OFF_TOWN) * UNIT;
  if (b.kind === "village") return (built(a.pop) + VILLAGE_OFF_TOWN) * UNIT;
  return (built(a.pop) + built(b.pop) + TOWN_GAP) * UNIT;
}
/** The widest gap there is, for the spacing grid's search. */
export const WIDEST_GAP = (2 * built(200000) + Math.max(TOWN_GAP, VILLAGE_OFF_TOWN)) * UNIT;

export interface Candidate extends Placed {
  key: string;
  evidence: Evidence;
}

/** Greedy choice over the whole region, best first: up to `want` candidates of each group (a county), and those
 * `must` names even past it (in their turn by score), each kept its `gap` off everything already settled. Choosing over the whole region at
 * once, not county by county, lets Prato (Buringh's 7,000) win over a modern suburb of Florence in the county next
 * door. Ties fall to the candidate's key, so the choice never depends on the order given. */
export function choose<C extends Candidate>(
  candidates: C[],
  score: (c: C) => number,
  want: (group: string) => number,
  groupOf: (c: C) => string,
  kind: "town" | "village",
  popOf: (c: C) => number,
  settled: Spacing<Settled>,
  must: (c: C) => boolean = () => false,
): C[] {
  const order = candidates
    .map((c) => ({ c, s: score(c) }))
    .filter((x) => x.s > -Infinity)
    .sort((a, b) => b.s - a.s || (a.c.key < b.c.key ? -1 : a.c.key > b.c.key ? 1 : 0));
  const out: C[] = [];
  const taken = new Map<string, number>();
  for (const { c } of order) {
    const group = groupOf(c);
    const n = taken.get(group) ?? 0;
    if (n >= want(group) && !must(c)) continue;
    const me = { kind, pop: popOf(c) };
    if (settled.clash(c.x, c.y, WIDEST_GAP, (p, d) => d >= gap(me, p))) continue;
    out.push(c);
    taken.set(group, n + 1);
    settled.add({ x: c.x, y: c.y, kind, pop: me.pop });
  }
  return out;
}
