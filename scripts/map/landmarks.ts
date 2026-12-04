// Evidence-based great buildings, castles/rocche, cathedrals, noble towers and harbours of 1490
// for Italy's 181 county seats and 459 small towns.
//
// Zero population, size, rank, or regional rules: every entry rests on site-specific historical
// evidence (built or begun by 1490, not demolished before 1490). Where nothing is found,
// "none found yet" is recorded. Hand-audited entries (`hand: true`) always override Wikidata.
//
// Usage:
//   npm run map:landmarks                  (merges cache + hand overrides, validates, writes review & credits)
//   npm run map:landmarks -- --fetch       (re-fetches Wikidata + Wikipedia caches first)
//   npm run map:landmarks -- --fetch-wd    (re-fetches Wikidata cache only)
//   npm run map:landmarks -- --fetch-wiki  (re-fetches Wikipedia seat/town architectural summaries only)
//   npm run map:landmarks -- --dry-run     (validates and writes out/landmarks-review.md without writing JSON)

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { CONTENT_DIR, ROOT } from "./paths.ts";
import type { CountyReview } from "../places/build.ts";
import { HAND as PLACES_HAND, REVIEW as PLACES_REVIEW } from "../places/build.ts";
import { normal } from "../places/rules.ts";

const CACHE_DIR = join(ROOT, "build/map");
const WIKIDATA_CACHE = join(CACHE_DIR, "landmarks-wikidata.json");
const WIKIPEDIA_SEATS_CACHE = join(CACHE_DIR, "landmarks-wiki-seats.json");
const TOWNS_1490_PATH = join(ROOT, "data/map/towns-1490.json");
const LANDMARKS_PATH = join(ROOT, "data/map/landmarks-1490.json");
const HARBOURS_PATH = join(ROOT, "data/map/harbours-1490.json");
const CREDITS_PATH = join(ROOT, "data/map/LANDMARKS-CREDITS.md");
const REVIEW_OUT = join(ROOT, "out/landmarks-review.md");

const USER_AGENT = "Portolan/0.1 (https://github.com/portolan; historical 1490 Italian landmarks research)";

export type BuildingKind =
  | "cathedral"
  | "church"
  | "friary"
  | "monastery"
  | "palazzo-comunale"
  | "signorial-palace"
  | "castle"
  | "hospital"
  | "loggia"
  | "bell-tower"
  | "baptistery"
  | "tower";

export interface LandmarkBuilding {
  name: string;
  kind: BuildingKind;
  order?: "Franciscan" | "Dominican" | "Augustinian" | "Servite" | "Carmelite" | "Benedictine" | "Cistercian" | "Olivetan" | "Carthusian" | "Umiliati" | "Vallombrosan" | "Camaldolese";
  at: [number, number];
  date: string;
  footprint?: [number, number];
  unfinished?: boolean;
  crane?: boolean;
  /** What its front was faced with, from its sources (read by crates/mapmesh's `evidence`). */
  face?: "white" | "striped" | "brick" | "tuff" | "travertine" | "sandstone" | "plaster";
  /** Its campanile's height in metres (0: it had one, of unknown height). */
  campanile?: number;
  /** Its walls' (or a tower's) height in metres. */
  high?: number;
  /** The piazza or sagrato before it, deep and wide in metres; `shell` as Siena's Campo. */
  piazza?: [number, number];
  shell?: boolean;
  /** Only its building site in 1490 (Pavia's new Duomo, begun 1488). */
  site?: boolean;
  source: string;
  licence: string;
  note?: string;
  hand?: boolean;
}

export interface WaterworkEntry {
  name: string;
  kind: "moat-canal" | "canal" | "moat" | "aqueduct";
  date: string;
  source: string;
  licence: string;
  note?: string;
  hand?: boolean;
}

export interface SeatEntry {
  county: string;
  name: string;
  seatTown: string;
  region: string;
  at: [number, number];
  see: boolean;
  inTowns1490?: boolean;
  towns1490Buildings?: string[];
  buildings: LandmarkBuilding[];
  waterworks?: WaterworkEntry[];
  nobleTowers?: {
    count?: number;
    /** How many stood in 1490, where the sources tell it apart from the medieval peak (`count`). */
    count1490?: number;
    note: string;
    source: string;
    licence: string;
  };
  status: "attested" | "in-towns-1490" | "none found yet";
  note?: string;
  hand?: boolean;
}

export interface SmallTownCastle {
  name: string;
  at: [number, number];
  date: string;
  source: string;
  licence: string;
  note?: string;
}

export interface SmallTownCathedral {
  name: string;
  at: [number, number];
  date: string;
  source: string;
  licence: string;
  note?: string;
}

export interface SmallTownTowers {
  count?: number;
  inTowns1490?: boolean;
  note: string;
  source: string;
  licence: string;
}

export interface SmallTownEntry {
  county: string;
  name: string;
  keyName?: string;
  region: string;
  at: [number, number];
  see: boolean;
  castle: SmallTownCastle | null;
  cathedral: SmallTownCathedral | null;
  nobleTowers: SmallTownTowers | null;
  status: "attested" | "none found yet";
  note?: string;
  hand?: boolean;
}

export interface LandmarksFile {
  about: string;
  sources: Record<string, string>;
  seats: SeatEntry[];
  smallTowns: SmallTownEntry[];
}

export interface HarbourPort {
  name: string;
  kind: "seat" | "smallTown";
  county: string;
  region: string;
  at: [number, number];
  form: "mole" | "natural-inlet" | "river-mouth" | "open-beach" | "none";
  works: string[];
  worksDetail?: string;
  inTowns1490?: boolean;
  source: string;
  licence: string;
  note?: string;
  hand?: boolean;
}

export interface RiverbankEntry {
  name: string;
  river: string;
  county: string;
  region: string;
  at: [number, number];
  walledEmbankment: boolean;
  extent: string;
  source: string;
  licence: string;
  note?: string;
  hand?: boolean;
}

export interface HarboursFile {
  about: string;
  sources: Record<string, string>;
  ports: HarbourPort[];
  riverbanks: RiverbankEntry[];
}

export interface WikidataLandmarkItem {
  qid: string;
  labelIt: string;
  labelEn: string;
  lon: number;
  lat: number;
  inc: number | null;
  dem: number | null;
  kinds: string[];
}

interface SeatTarget {
  county: string;
  name: string;
  seatTown: string;
  province: string;
  holder: string | null;
  region: string;
  lon: number;
  lat: number;
  port: boolean;
}

interface SmallTownTarget {
  county: string;
  name: string;
  keyName: string;
  region: string;
  lon: number;
  lat: number;
}

// Exact 181 Italian seats definition (matching scripts/content/walls.ts isItalianGeo).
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

// Historical/geographic region for each of the 181 Italian seats (+ Grasse/Briancon for small towns).
export const COUNTY_REGION: Record<string, string> = {
  aosta: "Aosta Valley",
  acqui: "Piedmont", alba: "Piedmont", alessandria: "Piedmont", asti: "Piedmont", biella: "Piedmont",
  "casale-monferrato": "Piedmont", cuneo: "Piedmont", ivrea: "Piedmont", mondovi: "Piedmont",
  novara: "Piedmont", ossola: "Piedmont", pinerolo: "Piedmont", saluzzo: "Piedmont", susa: "Piedmont",
  turin: "Piedmont", vercelli: "Piedmont",
  chiavari: "Liguria", genoa: "Liguria", imperia: "Liguria", "la-spezia": "Liguria", savona: "Liguria",
  nice: "Nice & Provence", grasse: "Nice & Provence", briancon: "Nice & Provence",
  bergamo: "Lombardy", brescia: "Lombardy", como: "Lombardy", crema: "Lombardy", cremona: "Lombardy",
  garda: "Lombardy", lecco: "Lombardy", lodi: "Lombardy", lomellina: "Lombardy", mantua: "Lombardy",
  milan: "Lombardy", pavia: "Lombardy", valcamonica: "Lombardy", valtellina: "Lombardy", varese: "Lombardy",
  lugano: "Ticino & Alpine Lombardy", ticino: "Ticino & Alpine Lombardy",
  rovereto: "Trentino", trento: "Trentino", fiemme: "Trentino",
  bassano: "Veneto", belluno: "Veneto", legnago: "Veneto", padua: "Veneto", rovigo: "Veneto",
  treviso: "Veneto", venice: "Veneto", verona: "Veneto", vicenza: "Veneto",
  carnia: "Friuli & Istria", gorizia: "Friuli & Istria", koper: "Friuli & Istria", "nova-gorica": "Friuli & Istria",
  pazin: "Friuli & Istria", pordenone: "Friuli & Istria", porec: "Friuli & Istria", pula: "Friuli & Istria",
  spilimbergo: "Friuli & Istria", tolmin: "Friuli & Istria", trieste: "Friuli & Istria", udine: "Friuli & Istria",
  cetina: "Dalmatia & Ragusa", "cres-rab": "Dalmatia & Ragusa", "dalmatian-islands": "Dalmatia & Ragusa",
  dubrovnik: "Dalmatia & Ragusa", knin: "Dalmatia & Ragusa", kotor: "Dalmatia & Ragusa",
  sibenik: "Dalmatia & Ragusa", split: "Dalmatia & Ragusa", trogir: "Dalmatia & Ragusa", zadar: "Dalmatia & Ragusa",
  bologna: "Emilia-Romagna", cesena: "Emilia-Romagna", ferrara: "Emilia-Romagna", forli: "Emilia-Romagna",
  frignano: "Emilia-Romagna", imola: "Emilia-Romagna", modena: "Emilia-Romagna", parma: "Emilia-Romagna",
  piacenza: "Emilia-Romagna", ravenna: "Emilia-Romagna", "reggio-emilia": "Emilia-Romagna",
  rimini: "Emilia-Romagna", "san-marino": "Emilia-Romagna",
  amiata: "Tuscany", arezzo: "Tuscany", casentino: "Tuscany", florence: "Tuscany", grosseto: "Tuscany",
  livorno: "Tuscany", lucca: "Tuscany", "massa-carrara": "Tuscany", mugello: "Tuscany",
  piombino: "Tuscany", pisa: "Tuscany", pistoia: "Tuscany", siena: "Tuscany", valdelsa: "Tuscany",
  valdichiana: "Tuscany", volterra: "Tuscany",
  gubbio: "Umbria", orvieto: "Umbria", perugia: "Umbria", spoleto: "Umbria", terni: "Umbria",
  ancona: "Marche", ascoli: "Marche", camerino: "Marche", fermo: "Marche", macerata: "Marche", urbino: "Marche",
  castelli: "Lazio", civitavecchia: "Lazio", frosinone: "Lazio", gaeta: "Lazio", latina: "Lazio",
  rieti: "Lazio", rome: "Lazio", sora: "Lazio", tivoli: "Lazio", viterbo: "Lazio",
  chieti: "Abruzzo & Molise", laquila: "Abruzzo & Molise", marsica: "Abruzzo & Molise",
  pescara: "Abruzzo & Molise", teramo: "Abruzzo & Molise", campobasso: "Abruzzo & Molise", isernia: "Abruzzo & Molise",
  avellino: "Campania", benevento: "Campania", caserta: "Campania", cilento: "Campania",
  naples: "Campania", salerno: "Campania",
  altamura: "Apulia", bari: "Apulia", barletta: "Apulia", brindisi: "Apulia", dauno: "Apulia",
  foggia: "Apulia", gargano: "Apulia", lecce: "Apulia", taranto: "Apulia",
  lagonegro: "Basilicata", matera: "Basilicata", melfi: "Basilicata", potenza: "Basilicata",
  castrovillari: "Calabria", catanzaro: "Calabria", cosenza: "Calabria", crotone: "Calabria",
  "reggio-calabria": "Calabria", rossano: "Calabria", "vibo-valentia": "Calabria",
  agrigento: "Sicily", caltanissetta: "Sicily", catania: "Sicily", enna: "Sicily", madonie: "Sicily",
  messina: "Sicily", palermo: "Sicily", ragusa: "Sicily", syracuse: "Sicily", taormina: "Sicily", trapani: "Sicily",
  alghero: "Sardinia", cagliari: "Sardinia", gallura: "Sardinia", "medio-campidano": "Sardinia",
  nuoro: "Sardinia", ogliastra: "Sardinia", oristano: "Sardinia", sassari: "Sardinia", sulcis: "Sardinia",
  ajaccio: "Corsica", bastia: "Corsica", corte: "Corsica", sartene: "Corsica",
};

// Actual historical 1490 seat town where county id/name is a district or differs from the seat coordinates.
export const SEAT_TOWN_NAME: Record<string, string> = {
  alessandria: "Tortona",
  amiata: "Pitigliano",
  barletta: "Trani",
  carnia: "Gemona del Friuli",
  casentino: "Anghiari",
  caserta: "Capua",
  castelli: "Velletri",
  castrovillari: "Cassano all'Ionio",
  cetina: "Sinj",
  cilento: "Sala Consilina",
  "cres-rab": "Krk (Veglia)",
  "dalmatian-islands": "Hvar (Lesina)",
  dauno: "Troia",
  fiemme: "Cavalese / Predazzo",
  frignano: "Pavullo nel Frignano",
  gaeta: "Gaeta",
  gallura: "Olbia (Terranova)",
  garda: "Salò",
  gargano: "Manfredonia",
  gorizia: "Grado",
  imperia: "Ventimiglia",
  latina: "Terracina",
  lomellina: "Lomello",
  madonie: "Cefalù",
  marsica: "Sulmona",
  "massa-carrara": "Carrara",
  "medio-campidano": "Sanluri",
  mugello: "Borgo San Lorenzo",
  "nova-gorica": "Gorizia",
  ogliastra: "Tortolì",
  ossola: "Pallanza / Intra (Verbania)",
  sartene: "Bonifacio",
  sora: "San Germano (Cassino)",
  sulcis: "Iglesias",
  ticino: "Bellinzona",
  valcamonica: "Breno",
  valdelsa: "Empoli",
  valdichiana: "Chiusi",
  valtellina: "Sondrio",
  "vibo-valentia": "Monteleone (Vibo Valentia)",
};

function haversineKm(lon1: number, lat1: number, lon2: number, lat2: number): number {
  const R = 6371;
  const dLat = ((lat2 - lat1) * Math.PI) / 180;
  const dLon = ((lon2 - lon1) * Math.PI) / 180;
  const a =
    Math.sin(dLat / 2) ** 2 +
    Math.cos((lat1 * Math.PI) / 180) * Math.cos((lat2 * Math.PI) / 180) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(a));
}

function loadSeatTargets(): SeatTarget[] {
  const dir = join(CONTENT_DIR, "provinces/europe");
  const seats: SeatTarget[] = [];
  for (const f of readdirSync(dir).sort()) {
    if (!f.endsWith(".json")) continue;
    const p = JSON.parse(readFileSync(join(dir, f), "utf8")) as {
      id: string;
      holder: string | null;
      counties: { id: string; name: string; seat: [number, number]; port?: [number, number] }[];
    };
    for (const c of p.counties ?? []) {
      if (!isItalianGeo(c.seat[0], c.seat[1], p.holder)) continue;
      seats.push({
        county: c.id,
        name: c.name,
        seatTown: SEAT_TOWN_NAME[c.id] ?? c.name,
        province: p.id,
        holder: p.holder,
        region: COUNTY_REGION[c.id] ?? "Other",
        lon: c.seat[0],
        lat: c.seat[1],
        port: !!c.port,
      });
    }
  }
  seats.sort((a, b) => a.county.localeCompare(b.county));
  return seats;
}

function loadSmallTownTargets(): SmallTownTarget[] {
  const hand = JSON.parse(readFileSync(PLACES_HAND, "utf8")) as {
    names: { name: string; county?: string; as: string }[];
  };
  const { counties } = JSON.parse(readFileSync(PLACES_REVIEW, "utf8")) as { counties: CountyReview[] };
  const origByAs = new Map<string, string>();
  for (const n of hand.names) {
    if (n.county) origByAs.set(`${n.county}|${normal(n.as)}`, n.name);
  }
  const out: SmallTownTarget[] = [];
  for (const c of counties) {
    const region = COUNTY_REGION[c.id] ?? "Other";
    for (const t of c.towns) {
      const keyName = origByAs.get(`${c.id}|${normal(t.name)}`) ?? t.name;
      out.push({
        county: c.id,
        name: t.name,
        keyName,
        region,
        lon: t.lonLat[0],
        lat: t.lonLat[1],
      });
    }
  }
  out.sort((a, b) => a.county.localeCompare(b.county) || a.name.localeCompare(b.name));
  return out;
}

function loadSees(): { name: string; at: [number, number]; note?: string }[] {
  const hand = JSON.parse(readFileSync(PLACES_HAND, "utf8")) as {
    sees: { name: string; at: [number, number]; note?: string }[];
  };
  return hand.sees;
}

function loadTowns1490(): {
  town: string;
  at: [number, number];
  small?: boolean;
  towers?: number;
  buildings?: { name: string }[];
  laid?: { buildings?: { name: string }[]; harbour?: unknown };
  cathedral?: unknown;
}[] {
  return (JSON.parse(readFileSync(TOWNS_1490_PATH, "utf8")) as { towns: [] }).towns;
}

// --- Wikidata SPARQL fetcher --------------------------------------------------------------------------------

async function fetchWikidataLandmarks(): Promise<WikidataLandmarkItem[]> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const labels =
    `OPTIONAL { ?item rdfs:label ?labelIt . FILTER(LANG(?labelIt) = "it") } ` +
    `OPTIONAL { ?item rdfs:label ?labelEn . FILTER(LANG(?labelEn) = "en") } ` +
    `OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem }`;
  const box =
    `SERVICE wikibase:box { ?item wdt:P625 ?coord . ` +
    `bd:serviceParam wikibase:cornerSouthWest "Point(6.5 36.5)"^^geo:wktLiteral . ` +
    `bd:serviceParam wikibase:cornerNorthEast "Point(19.0 46.6)"^^geo:wktLiteral . }`;

  const italyC = `VALUES ?c { wd:Q38 wd:Q238 wd:Q237 } ?item wdt:P17 ?c . ?item wdt:P625 ?coord .`;
  const adriaticC = `VALUES ?c { wd:Q224 wd:Q215 wd:Q236 wd:Q39 } ?item wdt:P17 ?c . ?item wdt:P625 ?coord .`;

  const queries: [string, string][] = [
    ["cathedral", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q2977 wd:Q2577114 wd:Q56242215 } ?item wdt:P31 ?t . ${box} ${labels} }`],
    ["basilica", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q163687 wd:Q120560 } ?item wdt:P31 ?t . ${box} ${labels} }`],
    ["church_pre1490", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q16970 . ${italyC} ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) ${labels} }`],
    ["church_adj_pre1490", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q16970 . ${adriaticC} ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) ${labels} }`],
    ["convent", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q1128397 wd:Q44613 wd:Q160742 } ?item wdt:P31 ?t . ${italyC} ${labels} }`],
    ["town_hall", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q25550691 wd:Q543654 wd:Q192611 } ?item wdt:P31 ?t . ${italyC} ${labels} }`],
    ["palace_pre1490", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q16560 . ${italyC} ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) ${labels} }`],
    ["castle_it", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q23413 wd:Q57831 wd:Q88291 wd:Q3939337 } ?item wdt:P31 ?t . ${italyC} ${labels} }`],
    ["castle_adj", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q23413 wd:Q57831 wd:Q88291 } ?item wdt:P31 ?t . ${adriaticC} ${labels} }`],
    ["tower_pre1490", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q12518 wd:Q200334 wd:Q1440300 wd:Q7829700 wd:Q1785071 } ?item wdt:P31 ?t . ${italyC} ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) ${labels} }`],
    ["baptistery_loggia_hosp", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q210077 wd:Q466544 } ?item wdt:P31 ?t . ${italyC} ${labels} }`],
    ["hospital_pre1490", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q16917 . ${italyC} ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) ${labels} }`],
    ["port_harbour", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { VALUES ?t { wd:Q44782 wd:Q283202 wd:Q39715 wd:Q215762 } ?item wdt:P31 ?t . ${italyC} ${labels} }`],
  ];

  const parseYear = (v?: string): number | null => {
    const m = v?.match(/^([+-]?\d+)-/);
    return m ? parseInt(m[1]!, 10) : null;
  };
  const parseCoord = (v?: string): [number, number] | null => {
    const m = v?.match(/Point\(([-0-9.eE]+)\s+([-0-9.eE]+)\)/);
    return m ? [parseFloat(m[1]!), parseFloat(m[2]!)] : null;
  };
  type SparqlResp = { results: { bindings: Record<string, { value: string }>[] } };

  const byQid = new Map<string, WikidataLandmarkItem>();
  const doneKinds = new Set<string>();
  if (existsSync(WIKIDATA_CACHE)) {
    const prev = JSON.parse(readFileSync(WIKIDATA_CACHE, "utf8")) as WikidataLandmarkItem[];
    for (const item of prev) {
      byQid.set(item.qid, item);
      for (const k of item.kinds) doneKinds.add(k);
    }
    console.log(`resuming Wikidata cache: ${byQid.size} items, done kinds: ${[...doneKinds].join(", ")}`);
  }
  for (const [kind, q] of queries) {
    if (doneKinds.has(kind)) {
      console.log(`skipping cached Wikidata ${kind}`);
      continue;
    }
    console.log(`fetching Wikidata ${kind}...`);
    let json: SparqlResp | null = null;
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        const r = await fetch("https://query.wikidata.org/sparql?format=json&query=" + encodeURIComponent(q), {
          headers: { "User-Agent": USER_AGENT, Accept: "application/sparql-results+json" },
          signal: AbortSignal.timeout(45_000),
        });
        if (r.ok) {
          json = (await r.json()) as SparqlResp;
          break;
        }
        if (r.status === 429 || r.status >= 500) {
          await new Promise((res) => setTimeout(res, 3000 * (attempt + 1)));
          continue;
        }
        throw new Error(`HTTP ${r.status}`);
      } catch (e) {
        if (attempt === 2) {
          console.error(`failed Wikidata ${kind}: ${String(e)}`);
          break;
        }
        await new Promise((res) => setTimeout(res, 3000 * (attempt + 1)));
      }
    }
    if (!json) continue;
    let added = 0;
    for (const b of json.results.bindings) {
      const qid = b.item?.value.split("/").pop();
      const coord = parseCoord(b.coord?.value);
      if (!qid || !coord) continue;
      if (coord[0] < 6.5 || coord[0] > 19.0 || coord[1] < 36.5 || coord[1] > 46.6) continue;
      const inc = parseYear(b.inc?.value);
      const dem = parseYear(b.dem?.value);
      const labelIt = b.labelIt?.value ?? "";
      const labelEn = b.labelEn?.value ?? "";
      const cur = byQid.get(qid);
      if (cur) {
        if (!cur.kinds.includes(kind)) cur.kinds.push(kind);
        if (inc !== null && (cur.inc === null || inc < cur.inc)) cur.inc = inc;
        if (dem !== null && (cur.dem === null || dem > cur.dem)) cur.dem = dem;
        if (!cur.labelIt && labelIt) cur.labelIt = labelIt;
        if (!cur.labelEn && labelEn) cur.labelEn = labelEn;
      } else {
        byQid.set(qid, { qid, labelIt, labelEn, lon: coord[0], lat: coord[1], inc, dem, kinds: [kind] });
        added++;
      }
    }
    console.log(`  ${kind}: ${json.results.bindings.length} rows (+${added} new, total ${byQid.size})`);
    writeFileSync(WIKIDATA_CACHE, JSON.stringify([...byQid.values()].sort((a, b) => a.qid.localeCompare(b.qid))));
    await new Promise((res) => setTimeout(res, 1500));
  }
  const items = [...byQid.values()].sort((a, b) => a.qid.localeCompare(b.qid));
  writeFileSync(WIKIDATA_CACHE, JSON.stringify(items));
  console.log(`saved ${items.length} Wikidata landmark items to ${WIKIDATA_CACHE}`);
  return items;
}

// --- Wikipedia fetcher for seats ----------------------------------------------------------------------------

type WikiPage = { missing?: string; title?: string; extract?: string; coordinates?: { lon: number; lat: number }[] };
type WikiResp = { query?: { pages?: Record<string, WikiPage>; geosearch?: { title: string; dist: number; lat: number; lon: number }[] } };

async function fetchJsonWithRetry<T>(url: string): Promise<T | null> {
  for (let attempt = 0; attempt < 4; attempt++) {
    try {
      const r = await fetch(url, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(15_000) });
      if (r.ok) {
        const text = await r.text();
        if (text.startsWith("{") || text.startsWith("[")) return JSON.parse(text) as T;
      }
      if (r.status === 429 || r.status >= 500) {
        await new Promise((res) => setTimeout(res, 2000 * (attempt + 1)));
        continue;
      }
      return null;
    } catch {
      await new Promise((res) => setTimeout(res, 2000 * (attempt + 1)));
    }
  }
  return null;
}

async function fetchWikiPage(lang: "it" | "en", title: string): Promise<WikiPage | null> {
  const url =
    `https://${lang}.wikipedia.org/w/api.php?action=query&prop=extracts|coordinates&explaintext=1&redirects=1&format=json&titles=` +
    encodeURIComponent(title);
  const j = await fetchJsonWithRetry<WikiResp>(url);
  const pages = j?.query?.pages;
  if (!pages) return null;
  const p = Object.values(pages)[0];
  if (!p || p.missing !== undefined) return null;
  return p;
}

function extractMonumentSections(text: string): string {
  const sections: string[] = [];
  const headingRx = /^(={2,4})\s*([^=\n]+?)\s*\1\s*$/gm;
  const matches = [...text.matchAll(headingRx)];
  for (let i = 0; i < matches.length; i++) {
    const m = matches[i]!;
    const level = m[1]!.length;
    const heading = m[2]!.trim();
    if (/^(monumenti|architetture|chiese|palazzi|castell|rocca|torri|porto|lungarn|fiumi|navigli|edifici|siti|landmarks|sights|architecture|monuments)/i.test(heading)) {
      const start = (m.index ?? 0) + m[0].length;
      let end = text.length;
      for (let j = i + 1; j < matches.length; j++) {
        if (matches[j]![1]!.length <= level) {
          end = matches[j]!.index ?? text.length;
          break;
        }
      }
      const body = text.slice(start, end).trim();
      if (body) sections.push(`### ${heading}\n${body.slice(0, 2800)}`);
    }
  }
  return sections.join("\n\n").slice(0, 8000);
}

async function fetchWikipediaSeatsCache(seats: SeatTarget[]): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const existing: Record<string, { title: string; lang: string; text: string }> = existsSync(WIKIPEDIA_SEATS_CACHE)
    ? JSON.parse(readFileSync(WIKIPEDIA_SEATS_CACHE, "utf8"))
    : {};
  let done = 0;
  for (const s of seats) {
    if (existing[s.county]) {
      done++;
      continue;
    }
    const cleanTitle = s.seatTown.replace(/\s*\([^)]*\)/g, "").split("/")[0]!.trim();
    const lang: "it" | "en" = s.region === "Dalmatia & Ragusa" || s.region === "Nice & Provence" ? "en" : "it";
    let page = await fetchWikiPage(lang, cleanTitle);
    if (!page && lang === "it") page = await fetchWikiPage("en", cleanTitle);
    if (page?.extract) {
      const mon = extractMonumentSections(page.extract);
      existing[s.county] = {
        title: page.title ?? cleanTitle,
        lang,
        text: (mon || page.extract.slice(0, 3000)),
      };
    } else {
      existing[s.county] = { title: cleanTitle, lang, text: "" };
    }
    done++;
    if (done % 25 === 0) {
      writeFileSync(WIKIPEDIA_SEATS_CACHE, JSON.stringify(existing));
      console.log(`  wiki seats: ${done}/${seats.length}`);
    }
    await new Promise((res) => setTimeout(res, 120));
  }
  writeFileSync(WIKIPEDIA_SEATS_CACHE, JSON.stringify(existing));
  console.log(`saved ${Object.keys(existing).length} seat Wikipedia monument summaries to ${WIKIPEDIA_SEATS_CACHE}`);
}

// --- Wikidata -> Landmark candidate mapping (only used when no hand override exists) -----------------------

function wdKindToBuildingKind(item: WikidataLandmarkItem): BuildingKind | null {
  const name = (item.labelIt || item.labelEn).toLowerCase();
  if (item.kinds.includes("cathedral")) return "cathedral";
  if (item.kinds.includes("baptistery_loggia_hosp")) {
    if (/battister|baptist/i.test(name)) return "baptistery";
    if (/loggia|broletto|mercato|mercanzia/i.test(name)) return "loggia";
    return "loggia";
  }
  if (item.kinds.includes("hospital_pre1490")) return "hospital";
  if (item.kinds.includes("castle_it") || item.kinds.includes("castle_adj")) return "castle";
  if (item.kinds.includes("town_hall")) return "palazzo-comunale";
  if (item.kinds.includes("tower_pre1490")) {
    if (/campanil|torre campanaria|bell tower/i.test(name)) return "bell-tower";
    return "tower";
  }
  if (item.kinds.includes("palace_pre1490")) {
    if (/comunal|pubblic|ragione|podest|broletto|priori|signoria|anziani|capitano|governatore|consoli/i.test(name)) {
      return "palazzo-comunale";
    }
    return "signorial-palace";
  }
  if (item.kinds.includes("convent")) {
    if (/convento|san francesco|santa chiara|san domenico|sant'agostino|servi|carmine|carmelit|francescan|domenican|agostinian/i.test(name)) {
      return "friary";
    }
    return "monastery";
  }
  if (item.kinds.includes("basilica") || item.kinds.includes("church_pre1490") || item.kinds.includes("church_adj_pre1490")) return "church";
  return null;
}

function isStandingIn1490(item: WikidataLandmarkItem): boolean {
  if (item.inc !== null && item.inc > 1490) return false;
  if (item.dem !== null && item.dem < 1490) return false;
  // Require explicit pre-1490 date except for cathedrals/castles/town halls (which still get audited)
  if (item.inc === null && !item.kinds.includes("cathedral")) return false;
  return true;
}

function buildAutoSeatBuildings(
  seat: SeatTarget,
  wdItems: WikidataLandmarkItem[],
  skipNames: Set<string>,
): LandmarkBuilding[] {
  const radiusKm = seat.county === "rome" ? 3.5 : 2.2;
  const near = wdItems
    .filter((w) => isStandingIn1490(w) && haversineKm(seat.lon, seat.lat, w.lon, w.lat) <= radiusKm)
    .map((w) => ({ w, kind: wdKindToBuildingKind(w), dist: haversineKm(seat.lon, seat.lat, w.lon, w.lat) }))
    .filter((x): x is { w: WikidataLandmarkItem; kind: BuildingKind; dist: number } => x.kind !== null);

  const prio: Record<BuildingKind, number> = {
    cathedral: 1,
    "palazzo-comunale": 2,
    castle: 3,
    baptistery: 4,
    "signorial-palace": 5,
    loggia: 6,
    friary: 7,
    "bell-tower": 8,
    hospital: 9,
    monastery: 10,
    church: 11,
    tower: 12,
  };
  near.sort((a, b) => prio[a.kind] - prio[b.kind] || (a.w.inc ?? 9999) - (b.w.inc ?? 9999) || a.dist - b.dist);

  const out: LandmarkBuilding[] = [];
  const seen = new Set<string>(skipNames);
  for (const { w, kind } of near) {
    const label = w.labelIt || w.labelEn;
    if (!label) continue;
    const key = normal(label);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({
      name: label,
      kind,
      at: [Number(w.lon.toFixed(5)), Number(w.lat.toFixed(5))],
      date: w.inc !== null ? String(w.inc) : "medieval (undated in Wikidata)",
      source: `Wikidata (${w.qid})`,
      licence: "CC0 1.0",
    });
    if (out.length >= 12) break;
  }
  return out;
}

// --- Validation, Credits, and Review Markdown ---------------------------------------------------------------

function validateLandmarks(file: LandmarksFile, harbours: HarboursFile | null): string[] {
  const errs: string[] = [];
  const post1490Rx = /\b(begun|built|founded|constructed|erected)\s+(?:in\s+)?(149[1-9]|15\d\d|16\d\d|17\d\d|18\d\d|19\d\d)\b/i;
  for (const s of file.seats) {
    if ("pop" in (s as unknown as Record<string, unknown>)) errs.push(`seat ${s.county}: forbidden pop field`);
    const skip = new Set((s.towns1490Buildings ?? []).map((x) => normal(x)));
    for (const b of s.buildings) {
      if (!b.source || !b.licence) errs.push(`seat ${s.county} / ${b.name}: missing source or licence`);
      if (skip.has(normal(b.name)) && !(s.county === "milan" && /duomo/i.test(b.name))) {
        errs.push(`seat ${s.county} / ${b.name}: duplicates towns-1490.json building`);
      }
      if (post1490Rx.test(b.date)) {
        errs.push(`seat ${s.county} / ${b.name}: suspicious post-1490 date "${b.date}"`);
      }
      if (b.crane && s.county !== "milan") {
        errs.push(`seat ${s.county} / ${b.name}: crane flag outside Milan without explicit check`);
      }
    }
  }
  for (const t of file.smallTowns) {
    if ("pop" in (t as unknown as Record<string, unknown>)) errs.push(`smallTown ${t.county}/${t.name}: forbidden pop field`);
    if (t.castle && (!t.castle.source || !t.castle.licence)) {
      errs.push(`smallTown ${t.county}/${t.name}: castle missing source/licence`);
    }
    if (t.cathedral && (!t.cathedral.source || !t.cathedral.licence)) {
      errs.push(`smallTown ${t.county}/${t.name}: cathedral missing source/licence`);
    }
    if (t.nobleTowers && (!t.nobleTowers.source || !t.nobleTowers.licence)) {
      errs.push(`smallTown ${t.county}/${t.name}: nobleTowers missing source/licence`);
    }
  }
  if (harbours) {
    for (const p of harbours.ports) {
      if (!p.source || !p.licence) errs.push(`port ${p.name}: missing source/licence`);
    }
    for (const r of harbours.riverbanks) {
      if (!r.source || !r.licence) errs.push(`riverbank ${r.name}: missing source/licence`);
    }
  }
  return errs;
}

function writeCredits(landmarks: LandmarksFile, harbours: HarboursFile | null): void {
  const lines: string[] = [
    "# Landmarks and Harbours of 1490 — Sources & Licences",
    "",
    "Data in `data/map/landmarks-1490.json` and `data/map/harbours-1490.json` is compiled strictly from site-specific historical evidence of what stood in 1490 (zero population, size, rank, or regional rules). Every source used is credited below with its licence.",
    "",
    "## Datasets & Structured Sources",
    "",
    "| Source | Scope | Licence |",
    "|---|---|---|",
    "| **Wikidata** (`https://www.wikidata.org/`) | Building coordinates (`P625`), types (`P31`), inception (`P571`), demolition (`P576`), QIDs across Italy, Istria and Dalmatia | **CC0 1.0 Universal (Public Domain Dedication)** |",
    "| **Wikipedia** (`it.wikipedia.org`, `en.wikipedia.org`, `fr.wikipedia.org`, `hr.wikipedia.org`) | Architectural histories, construction/demolition dates, fortification and harbour works per town | **CC BY-SA 4.0** |",
    "| **OpenStreetMap** (`https://www.openstreetmap.org/copyright`) | Building footprints and harbour/wall coordinates already surveyed in `data/map/towns-1490.json` | **ODbL 1.0** |",
    "| **Conrad Eubel**, *Hierarchia catholica medii aevi*, vol. II, 1431–1503 (Münster, 1914) | Episcopal sees standing in 1490 (cathedral list in `data/places/places-1490.json`) | **Public Domain** |",
    "",
    "## Period Views, Portolans & Historical Surveys (Public Domain)",
    "",
    "- **Francesco Rosselli**, *Pianta della Catena* (c. 1471–1482) — Florence walls, churches, Arno bridges and lungarni (Public Domain).",
    "- **Tavola Strozzi** (c. 1472, Museo di San Martino, Naples) — Naples harbour, Molo Grande, Castel Nuovo, Castel dell'Ovo and waterfront (Public Domain).",
    "- **Cristoforo de Grassi**, *Veduta di Genova nell'anno 1481* (1597 copy, Galata Museo del Mare) — Genoa Molo Vecchio, Lanterna, Darsena and Mandraccio (Public Domain).",
    "- **Jacopo de' Barbari**, *Venetie MD* (1500, Museo Correr) — Venice Arsenale, Bacino di San Marco, Riva degli Schiavoni, fondamente, churches and campanili (Public Domain).",
    "- **Antonio Lafreri**, *Pianta di Milano* (1573) — Milan Fossa Interna / Cerchia dei Navigli and street structure (Public Domain).",
    "- **Stefano Bonsignori**, *Nova pulcherrimae civitatis Florentiae topographia* (1584) — Florence convents, bridges and embankments (Public Domain).",
    "- **Portolans**: *Lo Compasso da Navigare* (1296), **Pietro Vesconte** (c. 1311–1325), **Grazioso Benincasa** (Ancona, 1460s–1480s) — Mediterranean and Adriatic harbours, anchorages, moles and river mouths (Public Domain).",
    "- **Emanuele Repetti**, *Dizionario geografico fisico storico della Toscana* (Florence, 1833–1846) — Tuscan towns, rocche, towers and ports (Public Domain).",
    "",
    "## Secondary Historical Reference Works (Factual Verification Only)",
    "",
    "- **Istituto della Enciclopedia Italiana (Treccani)**, *Enciclopedia Italiana* and *Dizionario Biografico degli Italiani* — factual verification of dates, sees, harbours and demolitions.",
    "- **Veneranda Fabbrica del Duomo di Milano** — construction chronology of Milan Cathedral (begun 1386; tiburio begun 1490).",
    "- **FAI (Fondo Ambiente Italiano)** and **MiC (Ministero della Cultura)** — monument dating verification.",
    "",
    "## Summary Counts",
    "",
    `- County seats documented in \`data/map/landmarks-1490.json\`: **${landmarks.seats.length}**`,
    `- Small towns documented in \`data/map/landmarks-1490.json\`: **${landmarks.smallTowns.length}**`,
    `- Ports documented in \`data/map/harbours-1490.json\`: **${harbours ? harbours.ports.length : 0}**`,
    `- Riverbanks documented in \`data/map/harbours-1490.json\`: **${harbours ? harbours.riverbanks.length : 0}**`,
    "",
  ];
  writeFileSync(CREDITS_PATH, lines.join("\n"));
}

function writeReviewMarkdown(landmarks: LandmarksFile, harbours: HarboursFile | null): void {
  mkdirSync(join(ROOT, "out"), { recursive: true });
  const lines: string[] = [
    "# Italy 1490 Landmarks, Rocche, Noble Towers & Harbours — Review",
    "",
    "Generated by `npm run map:landmarks` from `data/map/landmarks-1490.json` and `data/map/harbours-1490.json`.",
    "",
  ];

  // Regional summary for seats
  const byRegion = new Map<string, { seats: number; buildings: number; inTowns: number; under3: number; none: number }>();
  let totalBuildings = 0;
  let totalTowns1490Ref = 0;
  const under3Seats: SeatEntry[] = [];

  for (const s of landmarks.seats) {
    const r = byRegion.get(s.region) ?? { seats: 0, buildings: 0, inTowns: 0, under3: 0, none: 0 };
    const effectiveCount = s.buildings.length + (s.towns1490Buildings?.length ?? 0);
    r.seats++;
    r.buildings += s.buildings.length;
    r.inTowns += s.towns1490Buildings?.length ?? 0;
    if (effectiveCount < 3) {
      r.under3++;
      under3Seats.push(s);
    }
    if (s.status === "none found yet") r.none++;
    byRegion.set(s.region, r);
    totalBuildings += s.buildings.length;
    totalTowns1490Ref += s.towns1490Buildings?.length ?? 0;
  }

  lines.push("## 1. County Seats Summary by Region (181 seats)");
  lines.push("");
  lines.push("| Region | Seats | Buildings in landmarks-1490 | In towns-1490 | Combined | Seats < 3 | None found yet |");
  lines.push("|---|---:|---:|---:|---:|---:|---:|");
  for (const [reg, st] of [...byRegion.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    lines.push(`| ${reg} | ${st.seats} | ${st.buildings} | ${st.inTowns} | ${st.buildings + st.inTowns} | ${st.under3} | ${st.none} |`);
  }
  lines.push(`| **Total** | **${landmarks.seats.length}** | **${totalBuildings}** | **${totalTowns1490Ref}** | **${totalBuildings + totalTowns1490Ref}** | **${under3Seats.length}** | **${landmarks.seats.filter((s) => s.status === "none found yet").length}** |`);
  lines.push("");

  lines.push("## 2. Seats with Fewer Than 3 Buildings Found");
  lines.push("");
  if (under3Seats.length === 0) {
    lines.push("None.");
  } else {
    lines.push("| County | Seat Town | Region | Count | Status / Note |");
    lines.push("|---|---|---|---:|---|");
    for (const s of under3Seats) {
      const cnt = s.buildings.length + (s.towns1490Buildings?.length ?? 0);
      lines.push(`| \`${s.county}\` | ${s.seatTown} | ${s.region} | ${cnt} | ${s.status}${s.note ? ` — ${s.note}` : ""} |`);
    }
  }
  lines.push("");

  lines.push("## 3. All 181 County Seats (Per-Seat Counts)");
  lines.push("");
  lines.push("| County | Seat Town | Region | See | New | towns-1490 | Buildings |");
  lines.push("|---|---|---|:---:|---:|---:|---|");
  for (const s of landmarks.seats) {
    const names = [
      ...(s.towns1490Buildings ?? []).map((n) => `*(towns-1490)* ${n}`),
      ...s.buildings.map((b) => `${b.name} (${b.kind}${b.unfinished ? ", unfinished" : ""}${b.crane ? ", crane" : ""})`),
    ];
    lines.push(
      `| \`${s.county}\` | ${s.seatTown} | ${s.region} | ${s.see ? "yes" : "no"} | ${s.buildings.length} | ${s.towns1490Buildings?.length ?? 0} | ${names.length ? names.join("; ") : "*none found yet*"} |`,
    );
  }
  lines.push("");

  // Small towns summary
  const stByReg = new Map<string, { total: number; castle: number; cathedral: number; towers: number; none: number }>();
  for (const t of landmarks.smallTowns) {
    const r = stByReg.get(t.region) ?? { total: 0, castle: 0, cathedral: 0, towers: 0, none: 0 };
    r.total++;
    if (t.castle) r.castle++;
    if (t.cathedral) r.cathedral++;
    if (t.nobleTowers) r.towers++;
    if (t.status === "none found yet") r.none++;
    stByReg.set(t.region, r);
  }

  lines.push("## 4. Small Towns Summary by Region (459 towns)");
  lines.push("");
  lines.push("| Region | Towns | Castle / Rocca | Cathedral (See) | Noble Towers | None found yet |");
  lines.push("|---|---:|---:|---:|---:|---:|");
  let stTot = 0, stCas = 0, stCat = 0, stTow = 0, stNone = 0;
  for (const [reg, st] of [...stByReg.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    lines.push(`| ${reg} | ${st.total} | ${st.castle} | ${st.cathedral} | ${st.towers} | ${st.none} |`);
    stTot += st.total; stCas += st.castle; stCat += st.cathedral; stTow += st.towers; stNone += st.none;
  }
  lines.push(`| **Total** | **${stTot}** | **${stCas}** | **${stCat}** | **${stTow}** | **${stNone}** |`);
  lines.push("");

  lines.push("## 5. All 459 Small Towns");
  lines.push("");
  lines.push("| County | Town | Region | Castle / Rocca | Cathedral (See) | Noble Towers | Status |");
  lines.push("|---|---|---|---|---|---|---|");
  for (const t of landmarks.smallTowns) {
    const c = t.castle ? `${t.castle.name} (${t.castle.date})` : "—";
    const k = t.cathedral ? `${t.cathedral.name} (${t.cathedral.date})` : "—";
    const tw = t.nobleTowers ? `${t.nobleTowers.count ? `${t.nobleTowers.count} — ` : ""}${t.nobleTowers.note}` : "—";
    lines.push(`| \`${t.county}\` | ${t.name} | ${t.region} | ${c} | ${k} | ${tw} | ${t.status} |`);
  }
  lines.push("");

  if (harbours) {
    lines.push("## 6. Harbours of 1490");
    lines.push("");
    const byForm = new Map<string, number>();
    for (const p of harbours.ports) byForm.set(p.form, (byForm.get(p.form) ?? 0) + 1);
    lines.push(`Total ports listed: **${harbours.ports.length}** (` + [...byForm.entries()].map(([k, v]) => `${k}: ${v}`).join(", ") + ").");
    lines.push("");
    lines.push("| Name | Kind | County | Region | Form | Works | Source |");
    lines.push("|---|---|---|---|---|---|---|");
    for (const p of harbours.ports) {
      lines.push(`| ${p.name} | ${p.kind} | \`${p.county}\` | ${p.region} | ${p.form} | ${p.works.join(", ") || "—"} | ${p.source} |`);
    }
    lines.push("");

    lines.push("## 7. Riverbanks of 1490");
    lines.push("");
    lines.push("| Name | River | County | Walled Embankment in 1490 | Extent | Source |");
    lines.push("|---|---|---|:---:|---|---|");
    for (const r of harbours.riverbanks) {
      lines.push(`| ${r.name} | ${r.river} | \`${r.county}\` | ${r.walledEmbankment ? "yes" : "no"} | ${r.extent} | ${r.source} |`);
    }
    lines.push("");
  }

  writeFileSync(REVIEW_OUT, lines.join("\n"));
}

// --- Main CLI -----------------------------------------------------------------------------------------------

async function main(): Promise<void> {
  const args = new Set(process.argv.slice(2));
  const doFetch = args.has("--fetch");
  const doFetchWd = doFetch || args.has("--fetch-wd");
  const doFetchWiki = doFetch || args.has("--fetch-wiki");
  const dryRun = args.has("--dry-run");

  const seats = loadSeatTargets();
  const smallTowns = loadSmallTownTargets();
  const sees = loadSees();
  const towns1490 = loadTowns1490();
  console.log(`loaded ${seats.length} Italian county seats, ${smallTowns.length} small towns, ${sees.length} Eubel sees`);

  let wdItems: WikidataLandmarkItem[] = [];
  if (doFetchWd) {
    wdItems = await fetchWikidataLandmarks();
  } else if (existsSync(WIKIDATA_CACHE)) {
    wdItems = JSON.parse(readFileSync(WIKIDATA_CACHE, "utf8")) as WikidataLandmarkItem[];
    console.log(`loaded ${wdItems.length} cached Wikidata items from ${WIKIDATA_CACHE}`);
  } else {
    console.log(`no Wikidata cache at ${WIKIDATA_CACHE} (pass --fetch-wd to fetch; preserving existing hand entries)`);
  }

  if (doFetchWiki) {
    await fetchWikipediaSeatsCache(seats);
  }

  const existing: LandmarksFile | null = existsSync(LANDMARKS_PATH)
    ? (JSON.parse(readFileSync(LANDMARKS_PATH, "utf8")) as LandmarksFile)
    : null;
  const existingSeats = new Map((existing?.seats ?? []).map((s) => [s.county, s]));
  const existingSmall = new Map((existing?.smallTowns ?? []).map((t) => [`${t.county}|${normal(t.name)}`, t]));

  const isSeeNear = (lon: number, lat: number, name?: string): boolean => {
    const n = name ? normal(name) : "";
    return sees.some((s) => {
      const d = haversineKm(lon, lat, s.at[0], s.at[1]);
      if (d <= 2.5) return true;
      if (n && d <= 8 && normal(s.name) === n) return true;
      return false;
    });
  };

  const outSeats: SeatEntry[] = [];
  for (const s of seats) {
    const prev = existingSeats.get(s.county);
    if (prev?.hand) {
      outSeats.push(prev);
      continue;
    }
    const t1490 = towns1490.find((t) => !t.small && haversineKm(s.lon, s.lat, t.at[0], t.at[1]) <= 6);
    const laidNames = t1490?.laid?.buildings?.map((b) => b.name) ?? [];
    const partialNames = t1490?.buildings?.map((b) => b.name) ?? [];
    const t1490Names = laidNames.length > 0 ? laidNames : partialNames;
    const fullyInTowns1490 = laidNames.length > 0;
    const skip = new Set(t1490Names.map((n) => normal(n)));
    const buildings = fullyInTowns1490 ? [] : buildAutoSeatBuildings(s, wdItems, skip);
    outSeats.push({
      county: s.county,
      name: s.name,
      seatTown: s.seatTown,
      region: s.region,
      at: [s.lon, s.lat],
      see: isSeeNear(s.lon, s.lat, s.seatTown),
      ...(fullyInTowns1490 ? { inTowns1490: true } : {}),
      ...(t1490Names.length > 0 ? { towns1490Buildings: t1490Names } : {}),
      buildings,
      status: fullyInTowns1490 ? "in-towns-1490" : buildings.length > 0 ? "attested" : "none found yet",
    });
  }

  const outSmall: SmallTownEntry[] = [];
  for (const t of smallTowns) {
    const key = `${t.county}|${normal(t.name)}`;
    const prev = existingSmall.get(key);
    if (prev?.hand) {
      outSmall.push(prev);
      continue;
    }
    const nearCastle = wdItems.find(
      (w) => (w.kinds.includes("castle_it") || w.kinds.includes("castle_adj")) && (w.inc === null || w.inc <= 1490) && (w.dem === null || w.dem >= 1490) && haversineKm(t.lon, t.lat, w.lon, w.lat) <= 2.5,
    );
    const isSee = isSeeNear(t.lon, t.lat, t.name);
    const nearCathedral = isSee
      ? wdItems.find((w) => w.kinds.includes("cathedral") && haversineKm(t.lon, t.lat, w.lon, w.lat) <= 2.5)
      : undefined;
    const castle: SmallTownCastle | null = nearCastle
      ? {
          name: nearCastle.labelIt || nearCastle.labelEn,
          at: [Number(nearCastle.lon.toFixed(5)), Number(nearCastle.lat.toFixed(5))],
          date: nearCastle.inc !== null ? String(nearCastle.inc) : "medieval (undated in Wikidata)",
          source: `Wikidata (${nearCastle.qid})`,
          licence: "CC0 1.0",
        }
      : null;
    const cathedral: SmallTownCathedral | null = nearCathedral
      ? {
          name: nearCathedral.labelIt || nearCathedral.labelEn,
          at: [Number(nearCathedral.lon.toFixed(5)), Number(nearCathedral.lat.toFixed(5))],
          date: nearCathedral.inc !== null ? String(nearCathedral.inc) : "pre-1490 episcopal see (Eubel)",
          source: `Wikidata (${nearCathedral.qid}); Eubel (1490 see)`,
          licence: "CC0 1.0 / Public Domain",
        }
      : null;
    const hasAny = !!(castle || cathedral);
    outSmall.push({
      county: t.county,
      name: t.name,
      ...(t.keyName !== t.name ? { keyName: t.keyName } : {}),
      region: t.region,
      at: [Number(t.lon.toFixed(5)), Number(t.lat.toFixed(5))],
      see: isSee,
      castle,
      cathedral,
      nobleTowers: null,
      status: hasAny ? "attested" : "none found yet",
    });
  }

  const outFile: LandmarksFile = {
    about:
      existing?.about ??
      "Great buildings standing in 1490 in each of Italy's 181 county seats and castles, cathedrals and noble towers of its 459 small towns, strictly from site-specific historical evidence (zero population, size, rank, or regional rules). Built or begun by 1490 and not demolished before 1490. Hand-surveyed seats in data/map/towns-1490.json keep their buildings there without duplication.",
    sources: existing?.sources ?? {
      wikidata: "Wikidata items (P31, P625, P571, P576, P131; CC0 1.0)",
      wikipedia: "Italian, English, French and Croatian Wikipedia articles (CC BY-SA 4.0)",
      eubel: "Conrad Eubel, Hierarchia catholica medii aevi, vol. II, 1431-1503 (Münster, 1914; public domain): episcopal sees of 1490",
      osm: "OpenStreetMap contributors (ODbL 1.0, openstreetmap.org/copyright)",
      "towns-1490": "Hand-surveyed buildings already in data/map/towns-1490.json (kept there, not duplicated)",
      treccani: "Enciclopedia Italiana and Dizionario Biografico degli Italiani (Treccani; factual reference)",
      views: "Period views and surveys: Pianta della Catena (c. 1471-82), Tavola Strozzi (1472), Cristoforo de Grassi (1481), Jacopo de' Barbari (1500), Antonio Lafreri (1573) (public domain)",
    },
    seats: outSeats,
    smallTowns: outSmall,
  };

  const harbours: HarboursFile | null = existsSync(HARBOURS_PATH)
    ? (JSON.parse(readFileSync(HARBOURS_PATH, "utf8")) as HarboursFile)
    : null;

  const errs = validateLandmarks(outFile, harbours);
  if (errs.length > 0) {
    console.error(`Validation warnings/errors (${errs.length}):`);
    for (const e of errs.slice(0, 40)) console.error(`  - ${e}`);
  } else {
    console.log("validation passed (0 errors)");
  }

  if (!dryRun) {
    writeFileSync(LANDMARKS_PATH, JSON.stringify(outFile, null, 2) + "\n");
    writeCredits(outFile, harbours);
    console.log(`wrote ${LANDMARKS_PATH} and ${CREDITS_PATH}`);
  }
  writeReviewMarkdown(outFile, harbours);
  console.log(`wrote ${REVIEW_OUT}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
