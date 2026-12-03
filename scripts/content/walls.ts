// Assign each county seat's historical fortifications of 1490 (`walls`: 0..3 and `wallsSource`) strictly from
// site-specific evidence (curated surveys, Wikidata CC0 fortification items dated pre-1490 or plainly medieval,
// and coordinate-verified Wikipedia articles). No population thresholds, rank proxies, or regional rules are used;
// counties without site-specific evidence are left unwalled (`walls: 0`, `wallsSource: "none found yet"`).
//
// Usage:
//   npm run content:walls                 (uses cached build/walls/wikidata.json and wikipedia.json)
//   npm run content:walls -- --fetch      (re-fetches Wikidata and Wikipedia caches first)
//   npm run content:walls -- --fetch-wiki (fetches Wikipedia intro cache for seats without curated/Wikidata hits)
//   npm run content:walls -- --dry-run    (computes stats and review list without editing province JSONs)

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CONTENT_DIR, ROOT } from "../map/paths.ts";

const CACHE_DIR = join(ROOT, "build/walls");
const WIKIDATA_CACHE = join(CACHE_DIR, "wikidata.json");
const WIKIPEDIA_CACHE = join(CACHE_DIR, "wikipedia.json");
const CURATED_PATH = join(ROOT, "data/walls/curated.json");
const SOURCES_PATH = join(ROOT, "data/walls/sources.json");
const CREDITS_PATH = join(ROOT, "data/walls/CREDITS.md");
const REVIEW_PATH = join(ROOT, "out/walls-review.md");

const USER_AGENT = "Portolan/0.1 (https://github.com/portolan; historical 1490 fortifications research)";

interface WikidataItem {
  qid: string;
  label: string;
  desc?: string;
  lon: number;
  lat: number;
  inc: number | null;
  dem: number | null;
  kinds: string[];
}

interface WikiHit {
  title: string;
  match: string;
  sentence: string;
  distKm: number;
}

interface CuratedEntry {
  walls: number;
  source: string;
}

interface NationFile {
  id: string;
  name: string;
  capital: string;
  overlord?: string;
  government: { form: "monarchy" | "republic" | "theocracy" | "tribal"; title: string };
  culture: string;
  religion: string;
}

interface CultureFile {
  id: string;
  name: string;
  group: string;
}

interface CountyJson {
  id: string;
  name: string;
  people?: string;
  terrain: string;
  seat: [number, number];
  pop: number;
  slots: number;
  walls?: number;
  wallsSource?: string;
  port?: [number, number];
  resources?: unknown[];
  landmarks?: unknown[];
}

interface ProvinceJson {
  $schema?: string;
  id: string;
  name: string;
  holder: string | null;
  capital: string;
  counties: CountyJson[];
}

interface CountyRecord {
  continent: string;
  file: string;
  province: ProvinceJson;
  county: CountyJson;
  nation: NationFile | null;
  cultureGroup: string;
  region: string;
}

interface Decision {
  walls: number;
  source: string;
  basis: "evidence" | "none";
  detail: "curated" | "wikidata" | "wikipedia" | "none";
}

function haversineKm(lon1: number, lat1: number, lon2: number, lat2: number): number {
  const R = 6371;
  const dLat = ((lat2 - lat1) * Math.PI) / 180;
  const dLon = ((lon2 - lon1) * Math.PI) / 180;
  const a =
    Math.sin(dLat / 2) ** 2 +
    Math.cos((lat1 * Math.PI) / 180) * Math.cos((lat2 * Math.PI) / 180) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(a));
}

function loadAllCounties(): {
  records: CountyRecord[];
  provincesByFile: Map<string, ProvinceJson>;
} {
  const nations = new Map<string, NationFile>();
  for (const f of readdirSync(join(CONTENT_DIR, "nations"))) {
    if (!f.endsWith(".json")) continue;
    const n = JSON.parse(readFileSync(join(CONTENT_DIR, "nations", f), "utf8")) as NationFile;
    nations.set(n.id, n);
  }
  const cultures = new Map<string, string>(
    (JSON.parse(readFileSync(join(CONTENT_DIR, "cultures.json"), "utf8")) as CultureFile[]).map((c) => [c.id, c.group]),
  );
  const records: CountyRecord[] = [];
  const provincesByFile = new Map<string, ProvinceJson>();
  const continents = readdirSync(join(CONTENT_DIR, "provinces")).sort();
  for (const continent of continents) {
    const dir = join(CONTENT_DIR, "provinces", continent);
    for (const f of readdirSync(dir).sort()) {
      if (!f.endsWith(".json")) continue;
      const file = join(dir, f);
      const province = JSON.parse(readFileSync(file, "utf8")) as ProvinceJson;
      provincesByFile.set(file, province);
      const nation = province.holder ? (nations.get(province.holder) ?? null) : null;
      const cultureGroup = nation ? (cultures.get(nation.culture) ?? nation.culture) : "Unowned";
      for (const county of province.counties) {
        const region = classifyRegion(continent, province, county, nation, cultureGroup);
        records.push({ continent, file, province, county, nation, cultureGroup, region });
      }
    }
  }
  return { records, provincesByFile };
}

// Region classification is used only for grouping counts in out/walls-review.md (and guarding Japan/colonial areas
// against undated post-1490 fortification items in automated queries).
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
const HRE_CENTRAL_STATES = new Set([
  "hre",
  "austria",
  "bohemia",
  "brandenburg",
  "pomerania",
  "netherlands",
  "swiss",
  "teutonic-order",
  "livonian-order",
]);
const WESTERN_EU_STATES = new Set(["france", "brittany", "castile", "aragon", "portugal", "granada", "navarre"]);
const BRITISH_STATES = new Set(["england", "scotland"]);
const IRISH_STATES = new Set([
  "tir-eoghain",
  "connacht",
  "desmond",
  "thomond",
  "tir-conaill",
  "offaly",
  "ormond",
  "kildare",
  "clanricarde",
  "mccarthy-mor",
]);
const SCANDINAVIAN_STATES = new Set(["denmark", "sweden"]);
const EASTERN_EU_STATES = new Set(["poland", "hungary", "lithuania", "wallachia", "moldavia"]);
const RUS_STATES = new Set(["muscovy", "ryazan", "pskov"]);
const MAGHREB_STATES = new Set(["morocco", "tlemcen", "hafsids"]);
const PERSIA_CA_STATES = new Set([
  "aq-qoyunlu",
  "timurids",
  "shirvan",
  "hormuz",
  "gilan",
  "mazandaran",
  "shaki",
  "kartli",
  "imereti",
  "samtskhe",
  "kakheti",
  "mushasha",
]);
const ARABIA_STATES = new Set(["mecca", "tahirids", "oman", "zaydi-imamate", "kathiri", "mahra", "jabrids"]);
const INDIA_STATES = new Set([
  "delhi",
  "bahmanis",
  "vijayanagara",
  "bengal",
  "gujarat",
  "malwa",
  "mewar",
  "gajapatis",
  "sindh",
  "kashmir",
  "multan",
  "khandesh",
  "nepal",
  "kotte",
  "jaffna",
  "kandy",
  "ahom",
]);
const SE_ASIA_STATES = new Set([
  "ayutthaya",
  "cambodia",
  "lan-xang",
  "lan-na",
  "ava",
  "hanthawaddy",
  "mrauk-u",
  "champa",
  "dai-viet",
  "mohnyin",
  "hsenwi",
  "mong-nai",
  "hsipaw",
  "kengtung",
  "malacca",
  "majapahit",
  "sunda",
  "brunei",
  "pagaruyung",
  "pasai",
  "gelgel",
  "sulu",
  "pattani",
  "aru",
  "ternate",
  "tidore",
  "banjar",
  "bone",
  "gowa",
  "kedah",
  "kelantan",
  "luwu",
  "tondo",
]);
const STEPPE_STATES = new Set([
  "kazan",
  "crimea",
  "great-horde",
  "astrakhan",
  "kabarda",
  "tarki",
  "sibir",
  "kazakh",
  "uzbek",
  "northern-yuan",
  "oirat",
  "moghulistan",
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

function classifyRegion(
  continent: string,
  province: ProvinceJson,
  county: CountyJson,
  nation: NationFile | null,
  cultureGroup: string,
): string {
  const h = province.holder;
  if (!h || !nation) {
    if (continent === "oceania") return "Oceania";
    if (continent === "north-america" || continent === "south-america") return "Americas (unowned)";
    if (continent === "africa") return "Sub-Saharan Africa";
    return "Nomad & Unowned Lands";
  }
  if (h === "ottomans") return "Ottoman Lands";
  if (h === "ming") return "Ming China";
  if (cultureGroup === "Japanese" || h === "ryukyu") return "Japan";
  if (h === "joseon") return "Korea";
  if (isItalianGeo(county.seat[0], county.seat[1], h)) return "Italy";
  if (h === "savoy" || HRE_CENTRAL_STATES.has(h)) return "HRE & Central Europe";
  if (h === "venice" || h === "genoa" || h === "hospitallers" || h === "archipelago") return "Venetian & Latin East";
  if (STEPPE_STATES.has(h) || (nation.government.form === "tribal" && (continent === "asia" || continent === "europe"))) {
    return "Nomad & Unowned Lands";
  }
  if (h === "portugal" && province.id === "portuguese-morocco") return "Maghreb";
  if (h === "portugal" && continent === "africa") return "Sub-Saharan Africa";
  if (WESTERN_EU_STATES.has(h)) return "France & Iberia";
  if (BRITISH_STATES.has(h) || IRISH_STATES.has(h)) return "Britain & Ireland";
  if (SCANDINAVIAN_STATES.has(h)) return "Scandinavia";
  if (EASTERN_EU_STATES.has(h)) return "Poland, Hungary & Eastern Europe";
  if (RUS_STATES.has(h)) return "Rus'";
  if (MAGHREB_STATES.has(h)) return "Maghreb";
  if (h === "mamluks") return "Egypt & Levant";
  if (PERSIA_CA_STATES.has(h)) return "Persia & Central Asia";
  if (ARABIA_STATES.has(h)) return "Arabia";
  if (INDIA_STATES.has(h)) return "India & South Asia";
  if (SE_ASIA_STATES.has(h)) return "Southeast Asia";
  if (h === "rinpungpa" || h === "phagmodrupa") return "Tibet";
  if (continent === "africa") return "Sub-Saharan Africa";
  if (continent === "north-america" || continent === "south-america") return "Americas";
  if (continent === "oceania") return "Oceania";
  return "Nomad & Unowned Lands";
}

const VALID_WIKIDATA_KINDS = new Set([
  "city_walls",
  "city_walls_p131",
  "city_gate",
  "citadel",
  "fortified_town",
  "kremlin",
  "detinets",
  "kasbah",
  "alcazaba",
  "ksar",
  "medina",
  "chinese_wall",
  "fortress_pre1490",
  "pre1490_fort",
  "defensive_wall_pre1490",
  "fortification_pre1490",
]);

const CITADEL_KINDS = new Set(["citadel", "kremlin", "alcazaba"]);
const CIRCUIT_KINDS = new Set(["city_walls", "city_walls_p131", "city_gate", "chinese_wall", "defensive_wall_pre1490"]);
const MASONRY_WALL_KINDS = new Set(["city_walls", "city_walls_p131", "chinese_wall", "fortress_pre1490", "citadel", "alcazaba"]);
const MEDIEVAL_CLASS_KINDS = new Set(["detinets", "alcazaba", "chinese_wall"]);

const MEDIEVAL_LABEL_RX =
  /\b(medieval|middle ages|byzantine|romanesque|gothic|almohad|almoravid|marinid|abbasid|ayyubid|mamluk|seljuk|hafsid|zayyanid|nasrid|ming|song|tang|yuan|carolingian|norman|crusader|templars?|teutonic|barbarossa|philippe auguste|charles v|visconti|scaliger|piast|lusignan|1[0-4]th|15th)\b/i;
const EXCLUDED_LABEL_RX =
  /\b(acropolis|oppidum|hillfort|hill fort|cyclopean|pagoda tree|archaeological|excavations?|sagalassos|antioch in pisidia|laodikeia|cyrene|mycenae|tiryns|pallantion|cadmeia|elymian|punic|gallo-roman|celtic|bronze age|iron age|neolithic|star fort|vauban|world war|wwii|ww2|bunker|battery|colonial|presidio|maginot|atlantic wall|berlin wall|16th|17th|18th|19th|20th|hadrian|antonine|offa|danewirke|valdemarsmuren|limes|great wall|sirou|ansi city|saint-jean-d.acre)\b/i;
const EARTHEN_TEXT_RX =
  /\b(earthen|earthwork|earth-and-timber|timber-and-earth|mudbrick|mud-brick|mud brick|adobe|rammed earth|timber|wooden|wood|palisade|ostrog|detinets|pā)\b/i;
const MASONRY_TEXT_RX =
  /\b(stone|brick|masonry|limestone|sandstone|granite|flint|basalt|ashlar|towers?|bastions?|roman|byzantine|ming (?:city )?walls?|double walls?|triple walls?)\b/i;

function normalizePlaceName(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/ae/g, "a")
    .replace(/oe/g, "o")
    .replace(/ue/g, "u")
    .replace(/\bst\.?\s+/g, "saint ")
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

function placeNameMatches(countyName: string, otherName: string): boolean {
  const cn = normalizePlaceName(countyName);
  const on = normalizePlaceName(otherName);
  if (!cn || !on) return false;
  if (cn === on) return true;
  if (cn.length >= 4 && (on.startsWith(cn + " ") || on.endsWith(" " + cn) || on.includes(" " + cn + " "))) return true;
  if (on.length >= 4 && (cn.startsWith(on + " ") || cn.endsWith(" " + on))) return true;
  return false;
}

function filterWikidataItems(raw: WikidataItem[]): WikidataItem[] {
  return raw.filter((it) => {
    if (it.dem !== null && it.dem < 1490) return false;
    const text = `${it.label} ${it.desc ?? ""}`.trim();
    if (text && EXCLUDED_LABEL_RX.test(text)) return false;
    const goodKinds = it.kinds.filter((k) => VALID_WIKIDATA_KINDS.has(k));
    if (goodKinds.length === 0) return false;
    if (it.inc !== null) {
      if (it.inc > 1490) return false;
      // Reject ancient/prehistoric ruins (< 500 AD), except standing Roman city-wall circuits (100..499 AD)
      if (it.inc < 500) {
        if (it.inc < 100) return false;
        if (!goodKinds.some((k) => k === "city_walls" || k === "city_walls_p131")) return false;
      }
      return true;
    }
    // Undated items count only if plainly medieval by class or label/description
    if (goodKinds.some((k) => MEDIEVAL_CLASS_KINDS.has(k))) return true;
    if (text && MEDIEVAL_LABEL_RX.test(text)) return true;
    return false;
  });
}

function buildGrid<T extends { lon: number; lat: number }>(items: T[]): Map<string, T[]> {
  const grid = new Map<string, T[]>();
  for (const it of items) {
    const key = `${Math.floor(it.lon)},${Math.floor(it.lat)}`;
    let list = grid.get(key);
    if (!list) {
      list = [];
      grid.set(key, list);
    }
    list.push(it);
  }
  return grid;
}

function queryGrid<T extends { lon: number; lat: number }>(
  grid: Map<string, T[]>,
  lon: number,
  lat: number,
  maxKm: number,
): { item: T; km: number }[] {
  const gx = Math.floor(lon);
  const gy = Math.floor(lat);
  const hits: { item: T; km: number }[] = [];
  for (let dx = -1; dx <= 1; dx++) {
    for (let dy = -1; dy <= 1; dy++) {
      const cell = grid.get(`${gx + dx},${gy + dy}`);
      if (!cell) continue;
      for (const item of cell) {
        const km = haversineKm(lon, lat, item.lon, item.lat);
        if (km <= maxKm) hits.push({ item, km });
      }
    }
  }
  hits.sort((a, b) => a.km - b.km);
  return hits;
}

function levelFromWikidata(wdNear: { item: WikidataItem; km: number }[]): {
  level: number;
  chosen: WikidataItem;
} {
  const textOf = (it: WikidataItem) => `${it.label} ${it.desc ?? ""}`.trim();
  const isEarthen = (it: WikidataItem) =>
    it.kinds.every((k) => k === "detinets" || k === "ksar") || EARTHEN_TEXT_RX.test(textOf(it));
  const isCitadel = (it: WikidataItem) =>
    it.kinds.some((k) => CITADEL_KINDS.has(k)) || /\b(citadel|alcazaba|kremlin)\b/i.test(textOf(it));
  const isCircuit = (it: WikidataItem) =>
    it.kinds.some((k) => CIRCUIT_KINDS.has(k)) || /\b(city walls?|town walls?|muralla|cerca|enceinte|ramparts?)\b/i.test(textOf(it));
  const isMasonryCircuit = (it: WikidataItem) =>
    !isEarthen(it) &&
    (it.kinds.some((k) => MASONRY_WALL_KINDS.has(k)) ||
      (it.kinds.some((k) => k === "city_gate" || k === "defensive_wall_pre1490") && MASONRY_TEXT_RX.test(textOf(it))));

  const citadelHit = wdNear.find((x) => isCitadel(x.item) && !isEarthen(x.item));
  const circuitHit = wdNear.find((x) => isCircuit(x.item));
  const masonryHit = wdNear.find((x) => isMasonryCircuit(x.item));

  // Level 3: a citadel or castle in the circuit (both a citadel/alcazaba/kremlin and a wall/gate circuit attested).
  if (citadelHit && circuitHit && citadelHit.item.qid !== circuitHit.item.qid) {
    return { level: 3, chosen: citadelHit.item };
  }
  // Level 2: masonry wall circuit with towers / stone fortress / standalone stone citadel.
  if (masonryHit) {
    return { level: 2, chosen: masonryHit.item };
  }
  // Level 1: earthen, palisade, timber, simple circuit, or single gate/fortified-town attestation.
  return { level: 1, chosen: wdNear[0]!.item };
}

function levelFromWikipedia(wiki: WikiHit): number {
  const s = wiki.sentence;
  const earthen = EARTHEN_TEXT_RX.test(s);
  const hasCircuit = /\b(city walls?|town walls?|walled (?:city|town|medina|old town)|medieval walls?|roman walls?|byzantine walls?|ming (?:city )?walls?|stone walls?|brick walls?|defensive walls?|ramparts?|enceinte|fortifications?)\b/i.test(s);
  const hasCitadel = /\b(citadel|kremlin|alcazaba|castle|fortress)\b/i.test(s);
  if (!earthen && hasCitadel && hasCircuit && /\b(citadel|kremlin|alcazaba)\b/i.test(s)) {
    return 3;
  }
  if (
    !earthen &&
    (MASONRY_TEXT_RX.test(s) || /\b(citadel|alcazaba|kremlin|fortress city)\b/i.test(s))
  ) {
    return 2;
  }
  return 1;
}

function decideCounty(
  rec: CountyRecord,
  curated: Record<string, CuratedEntry>,
  wdGrid: Map<string, WikidataItem[]>,
  wikiHits: Record<string, WikiHit>,
): Decision {
  const { continent, province, county, region } = rec;
  const h = province.holder;

  // 1. Hand-checked curated survey (all Italian seats + sourced world seats)
  const cur = curated[county.id];
  if (cur) {
    return { walls: cur.walls, source: cur.source, basis: "evidence", detail: "curated" };
  }

  // Regions where post-1490 colonial or early-modern walls dominate Wikidata require explicit 500..1490 inception dates.
  const strictPre1490 =
    continent === "north-america" ||
    continent === "south-america" ||
    continent === "oceania" ||
    region === "Japan" ||
    region === "Nomad & Unowned Lands" ||
    !h ||
    (continent === "africa" && !MAGHREB_STATES.has(h) && h !== "mamluks" && h !== "portugal");

  // 2. Wikidata fortification evidence (within 4 km, or up to 12 km only if label names the county)
  const wdNear =
    region === "Japan"
      ? []
      : queryGrid(wdGrid, county.seat[0], county.seat[1], 12).filter(({ item, km }) => {
          const goodKinds = item.kinds.filter((k) => VALID_WIKIDATA_KINDS.has(k));
          // Exclude rural village ksour (ksar alone does not attest a walled city/town)
          if (goodKinds.every((k) => k === "ksar")) return false;
          if (strictPre1490 && (item.inc === null || item.inc < 500 || item.inc > 1490)) return false;
          if (km > 4.0 && !(item.label && placeNameMatches(county.name, item.label))) return false;
          return true;
        });

  if (wdNear.length > 0) {
    const { level, chosen } = levelFromWikidata(wdNear);
    const label = chosen.label || chosen.kinds.find((k) => VALID_WIKIDATA_KINDS.has(k))!.replace(/_/g, " ");
    const datePart = chosen.inc !== null ? `, built ${chosen.inc}` : "";
    return {
      walls: level,
      source: `Wikidata (CC0): ${label} (${chosen.qid}${datePart})`,
      basis: "evidence",
      detail: "wikidata",
    };
  }

  // 3. Wikipedia seat article evidence (coordinate-verified, pre-1490 filtered)
  const wiki = wikiHits[county.id];
  if (wiki) {
    const level = levelFromWikipedia(wiki);
    return {
      walls: level,
      source: `Wikipedia (CC BY-SA 4.0): ${wiki.title} ("${wiki.match}")`,
      basis: "evidence",
      detail: "wikipedia",
    };
  }

  // 4. No site-specific evidence found
  return {
    walls: 0,
    source: "none found yet",
    basis: "none",
    detail: "none",
  };
}

async function fetchWikidataCache(): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const queries: [string, string][] = [
    ["city_walls", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["city_walls_p131", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . FILTER NOT EXISTS { ?item wdt:P625 ?own } ?item wdt:P131 ?place . ?place wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["city_gate", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q82117 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["citadel", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q88291 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["fortified_town", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q677678 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["kremlin", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q263274 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["detinets", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q27404 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["kasbah", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q89468 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["alcazaba", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q91717 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["ksar", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q89691 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["medina", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q1128906 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["chinese_wall", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q9306132 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["fortress_pre1490", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57831 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["pre1490_fort", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q1785071 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["defensive_wall_pre1490", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57346 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
    ["fortification_pre1490", 'SELECT DISTINCT ?item ?label ?desc ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57821 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } OPTIONAL { ?item schema:description ?desc . FILTER(LANG(?desc) = "en") } }'],
  ];
  const parseYear = (v?: string): number | null => {
    const m = v?.match(/^([+-]?\d+)-/);
    return m ? parseInt(m[1]!, 10) : null;
  };
  const parseCoord = (v?: string): [number, number] | null => {
    const m = v?.match(/Point\(([-0-9.eE]+)\s+([-0-9.eE]+)\)/);
    return m ? [parseFloat(m[1]!), parseFloat(m[2]!)] : null;
  };
  type SparqlResponse = { results: { bindings: Record<string, { value: string }>[] } };
  const byQid = new Map<string, WikidataItem>();
  for (const [kind, q] of queries) {
    console.log(`fetching Wikidata ${kind}...`);
    let json: SparqlResponse | null = null;
    for (let attempt = 0; attempt < 6; attempt++) {
      try {
        const r = await fetch("https://query.wikidata.org/sparql?format=json&query=" + encodeURIComponent(q), {
          headers: { "User-Agent": USER_AGENT },
          signal: AbortSignal.timeout(45_000),
        });
        if (r.ok) {
          json = (await r.json()) as SparqlResponse;
          break;
        }
        if (r.status === 429 || r.status >= 500) {
          await new Promise((res) => setTimeout(res, 3000 * (attempt + 1)));
          continue;
        }
        throw new Error(`HTTP ${r.status}`);
      } catch (e) {
        if (attempt === 5) throw e;
        await new Promise((res) => setTimeout(res, 3000 * (attempt + 1)));
      }
    }
    if (!json) continue;
    for (const b of json.results.bindings) {
      const qid = b.item?.value.split("/").pop();
      const coord = parseCoord(b.coord?.value);
      if (!qid || !coord) continue;
      const inc = parseYear(b.inc?.value);
      const dem = parseYear(b.dem?.value);
      const label = b.label?.value ?? "";
      const desc = b.desc?.value ?? "";
      const cur = byQid.get(qid);
      if (cur) {
        if (!cur.kinds.includes(kind)) cur.kinds.push(kind);
        if (inc !== null && (cur.inc === null || inc < cur.inc)) cur.inc = inc;
        if (dem !== null && (cur.dem === null || dem > cur.dem)) cur.dem = dem;
        if (!cur.label && label) cur.label = label;
        if (!cur.desc && desc) cur.desc = desc;
      } else {
        byQid.set(qid, { qid, label, ...(desc ? { desc } : {}), lon: coord[0], lat: coord[1], inc, dem, kinds: [kind] });
      }
    }
    await new Promise((res) => setTimeout(res, 1500));
  }
  const items = [...byQid.values()].sort((a, b) => a.qid.localeCompare(b.qid));
  writeFileSync(WIKIDATA_CACHE, JSON.stringify(items));
  console.log(`saved ${items.length} Wikidata items to ${WIKIDATA_CACHE}`);
}

async function fetchWikipediaCache(
  records: CountyRecord[],
  curated: Record<string, CuratedEntry>,
  wdGrid: Map<string, WikidataItem[]>,
): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const targets = records.filter((r) => {
    if (curated[r.county.id]) return false;
    if (r.region === "Japan") return false;
    const wdHit = queryGrid(wdGrid, r.county.seat[0], r.county.seat[1], 12).some(
      ({ item, km }) =>
        !item.kinds.every((k) => k === "ksar") && (km <= 4.0 || Boolean(item.label && placeNameMatches(r.county.name, item.label))),
    );
    if (wdHit) return false;
    return true;
  });
  console.log(`checking Wikipedia intros for ${targets.length} unmatched seats...`);
  const wallRx =
    /\b(city walls?|town walls?|walled (?:city|town|medina|settlement|fortress|old town)|fortified (?:city|town|port|capital|settlement)|medieval walls?|roman walls?|byzantine walls?|ming (?:city )?walls?|defensive walls?|stone walls?|brick walls?|ramparts?|citadel|kremlin|kasbah|alcazaba|fortress city|palisaded (?:town|village|settlement))\b/i;
  const pre1490Rx =
    /\b(roman|byzantine|medieval|middle ages|ming|song|tang|yuan|almohad|almoravid|marinid|abbasid|ayyubid|mamluk|seljuk|hafsid|zayyanid|nasrid|timurid|visconti|scaliger|norman|crusader|carolingian|teutonic|moorish|pre-columbian|inca|maya|iroquois|mississippian|māori|maori|5th|6th|7th|8th|9th|10th|11th|12th|13th|14th|15th|\b[5-9]\d\d\b|1[0-4]\d\d)\b/i;
  const builtPost1490Rx =
    /\b(built|constructed|erected|walled|fortified|founded|established|completed)\b[^.]{0,60}\b(15\d\d|16\d\d|17\d\d|18\d\d|19\d\d|16th|17th|18th|19th|20th|sixteenth|seventeenth|eighteenth|nineteenth|twentieth|colonial|vauban|star fort|bastion fort|plantation of ulster)\b/i;
  const post1490Rx =
    /\b(15\d\d|16\d\d|17\d\d|18\d\d|19\d\d|16th|17th|18th|19th|20th|sixteenth|seventeenth|eighteenth|nineteenth|twentieth|colonial|spaniards?|louis xiii|louis xiv|french revolution|vauban|star fort|bastion fort|world war|wwii|ww2)\b/i;
  const ancientOnlyRx =
    /\b(until the [1-9](?:st|nd|rd|th) century|ammianus|herodotus|strabo|pliny|pausanias|thucydides|livy|tacitus)\b/i;
  const negRx = /\b(unwalled|without walls|never walled|no walls|not walled|ruined|abandoned)\b/i;

  type WikiPage = { title?: string; extract?: string; coordinates?: { lon: number; lat: number }[] };
  type WikiResponse = {
    query?: {
      normalized?: { from: string; to: string }[];
      redirects?: { from: string; to: string }[];
      pages?: Record<string, WikiPage>;
    };
  };
  const results: Record<string, WikiHit> = {};
  const BATCH = 20;
  for (let i = 0; i < targets.length; i += BATCH) {
    const batch = targets.slice(i, i + BATCH);
    const titles = [...new Set(batch.map((r) => r.county.name))];
    const url =
      "https://en.wikipedia.org/w/api.php?action=query&prop=extracts|coordinates&exintro=1&explaintext=1&exlimit=20&colimit=50&redirects=1&format=json&titles=" +
      encodeURIComponent(titles.join("|"));
    let json: WikiResponse | null = null;
    for (let attempt = 0; attempt < 4; attempt++) {
      try {
        const r = await fetch(url, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(15_000) });
        if (r.ok) {
          json = (await r.json()) as WikiResponse;
          break;
        }
        await new Promise((res) => setTimeout(res, 2000 * (attempt + 1)));
      } catch {
        await new Promise((res) => setTimeout(res, 2000 * (attempt + 1)));
      }
    }
    if (json?.query?.pages) {
      const normMap = new Map((json.query.normalized ?? []).map((x) => [x.from, x.to]));
      const redirMap = new Map((json.query.redirects ?? []).map((x) => [x.from, x.to]));
      const resolveTitle = (name: string): string => {
        const n = normMap.get(name) ?? name;
        return redirMap.get(n) ?? n;
      };
      for (const p of Object.values(json.query.pages)) {
        if (!p.extract || !p.coordinates?.length || !p.title) continue;
        const co = p.coordinates[0]!;
        for (const r of batch) {
          if (resolveTitle(r.county.name) !== p.title) continue;
          const dist = haversineKm(r.county.seat[0], r.county.seat[1], co.lon, co.lat);
          if (dist > 15) continue;
          const sentences = p.extract.split(/(?<=[.!?])\s+/);
          for (const sent of sentences) {
            const m = sent.match(wallRx);
            if (!m) continue;
            if (negRx.test(sent)) continue;
            if (ancientOnlyRx.test(sent)) continue;
            if (builtPost1490Rx.test(sent)) continue;
            if (post1490Rx.test(sent)) continue;
            // Require explicit pre-1490/medieval evidence in the sentence so undated/later walls never match
            if (!pre1490Rx.test(sent)) continue;
            results[r.county.id] = {
              title: p.title,
              match: m[0],
              sentence: sent.slice(0, 220),
              distKm: Math.round(dist * 10) / 10,
            };
            break;
          }
        }
      }
    }
    if ((i / BATCH) % 25 === 0) {
      console.log(`  wiki progress: ${i}/${targets.length}, matches: ${Object.keys(results).length}`);
    }
    await new Promise((res) => setTimeout(res, 350));
  }
  writeFileSync(WIKIPEDIA_CACHE, JSON.stringify(results, null, 2) + "\n");
  console.log(`saved ${Object.keys(results).length} Wikipedia matches to ${WIKIPEDIA_CACHE}`);
}

function writeCredits(): void {
  const sources = JSON.parse(readFileSync(SOURCES_PATH, "utf8")) as {
    note: string;
    datasets: { title: string; url: string; author: string; license: string; use: string }[];
  };
  const lines: string[] = [
    "# Historical Walls of 1490 — Sources & Credits",
    "",
    sources.note,
    "",
    "## Datasets",
    "",
  ];
  for (const d of sources.datasets) {
    lines.push(`- **${d.title}** — ${d.author} (${d.license}). ${d.url}`);
    lines.push(`  - Use: ${d.use}`);
  }
  lines.push("");
  writeFileSync(CREDITS_PATH, lines.join("\n"));
}

function reorderCounty(c: CountyJson, walls: number, wallsSource: string): CountyJson {
  const out: Record<string, unknown> = { id: c.id, name: c.name };
  if (c.people !== undefined) out.people = c.people;
  out.terrain = c.terrain;
  out.seat = c.seat;
  out.pop = c.pop;
  out.slots = c.slots;
  out.walls = walls;
  out.wallsSource = wallsSource;
  if (c.port !== undefined) out.port = c.port;
  if (c.resources !== undefined) out.resources = c.resources;
  if (c.landmarks !== undefined) out.landmarks = c.landmarks;
  return out as unknown as CountyJson;
}

async function main(): Promise<void> {
  const args = new Set(process.argv.slice(2));
  const dryRun = args.has("--dry-run");
  const doFetch = args.has("--fetch");
  const doFetchWiki = args.has("--fetch-wiki");

  const { records, provincesByFile } = loadAllCounties();
  const curatedFile = JSON.parse(readFileSync(CURATED_PATH, "utf8")) as { counties: Record<string, CuratedEntry> };
  const curated = curatedFile.counties;

  const allIds = new Set(records.map((r) => r.county.id));
  for (const id of Object.keys(curated)) {
    if (!allIds.has(id)) throw new Error(`curated.json: unknown county id "${id}"`);
  }

  if (doFetch || !existsSync(WIKIDATA_CACHE)) {
    await fetchWikidataCache();
  }
  const rawWd = JSON.parse(readFileSync(WIKIDATA_CACHE, "utf8")) as WikidataItem[];
  const validWd = filterWikidataItems(rawWd);
  const wdGrid = buildGrid(validWd);

  if (doFetch || doFetchWiki) {
    await fetchWikipediaCache(records, curated, wdGrid);
  }
  const wikiHits: Record<string, WikiHit> = existsSync(WIKIPEDIA_CACHE)
    ? (JSON.parse(readFileSync(WIKIPEDIA_CACHE, "utf8")) as Record<string, WikiHit>)
    : {};

  interface Row {
    rec: CountyRecord;
    dec: Decision;
  }
  const rows: Row[] = [];
  for (const rec of records) {
    const dec = decideCounty(rec, curated, wdGrid, wikiHits);
    rows.push({ rec, dec });
  }

  if (!dryRun) {
    const decById = new Map(rows.map((r) => [r.rec.county.id, r.dec]));
    for (const [file, prov] of provincesByFile) {
      prov.counties = prov.counties.map((c) => {
        const d = decById.get(c.id)!;
        return reorderCounty(c, d.walls, d.source);
      });
      writeFileSync(file, JSON.stringify(prov, null, 2) + "\n");
    }
    writeCredits();
  }

  // Group stats by region
  const byRegion = new Map<string, Row[]>();
  for (const row of rows) {
    let list = byRegion.get(row.rec.region);
    if (!list) {
      list = [];
      byRegion.set(row.rec.region, list);
    }
    list.push(row);
  }

  const regions = [...byRegion.keys()].sort();
  const reviewLines: string[] = [
    "# Historical Walls of 1490 — Evidence-Only Review List",
    "",
    `Total counties: ${rows.length}. Generated by \`scripts/content/walls.ts\` strictly from site-specific evidence (curated, Wikidata, Wikipedia). No population, rank, or regional rules.`,
    "",
    "## Summary by Region",
    "",
    "| Region | Total | w0 (total) | w0 (evidenced) | w1 | w2 | w3 | Evidence | None found yet |",
    "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
  ];

  const totW = [0, 0, 0, 0];
  let totW0Ev = 0;
  let totEv = 0;
  let totNone = 0;

  for (const reg of regions) {
    const list = byRegion.get(reg)!;
    const w = [0, 0, 0, 0];
    let w0Ev = 0;
    let ev = 0;
    let none = 0;
    for (const r of list) {
      w[r.dec.walls]!++;
      totW[r.dec.walls]!++;
      if (r.dec.basis === "evidence") {
        ev++;
        totEv++;
        if (r.dec.walls === 0) {
          w0Ev++;
          totW0Ev++;
        }
      } else {
        none++;
        totNone++;
      }
    }
    reviewLines.push(`| ${reg} | ${list.length} | ${w[0]} | ${w0Ev} | ${w[1]} | ${w[2]} | ${w[3]} | ${ev} | ${none} |`);
  }
  reviewLines.push(
    `| **World Total** | **${rows.length}** | **${totW[0]}** | **${totW0Ev}** | **${totW[1]}** | **${totW[2]}** | **${totW[3]}** | **${totEv}** | **${totNone}** |`,
    "",
  );

  // List of counties with walls grouped by region
  reviewLines.push("## Counties with Walls (by Region)", "");
  for (const reg of regions) {
    const walled = byRegion
      .get(reg)!
      .filter((r) => r.dec.walls > 0)
      .sort((a, b) => a.rec.county.id.localeCompare(b.rec.county.id));
    if (walled.length === 0) continue;
    reviewLines.push(`### ${reg} (${walled.length} walled)`, "");
    for (const r of walled) {
      reviewLines.push(
        `- \`${r.rec.county.id}\` | ${r.rec.county.name} | w=${r.dec.walls} | ${r.dec.detail} | ${r.dec.source}`,
      );
    }
    reviewLines.push("");
  }

  // Also list evidenced open (walls = 0) counties for completeness
  const openEvidenced = rows
    .filter((r) => r.dec.walls === 0 && r.dec.basis === "evidence")
    .sort((a, b) => a.rec.region.localeCompare(b.rec.region) || a.rec.county.id.localeCompare(b.rec.county.id));
  if (openEvidenced.length > 0) {
    reviewLines.push(`## Evidenced Unwalled Seats (${openEvidenced.length})`, "");
    for (const r of openEvidenced) {
      reviewLines.push(`- \`${r.rec.county.id}\` (${r.rec.region}) | ${r.rec.county.name} | w=0 | ${r.dec.source}`);
    }
    reviewLines.push("");
  }

  mkdirSync(join(ROOT, "out"), { recursive: true });
  writeFileSync(REVIEW_PATH, reviewLines.join("\n"));

  console.log(reviewLines.slice(0, regions.length + 12).join("\n"));
  console.log(`\nwrote review list: ${REVIEW_PATH} (${reviewLines.length} lines)`);
  if (!dryRun) console.log(`updated ${provincesByFile.size} province files and wrote ${CREDITS_PATH}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
