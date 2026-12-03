// Assign each county seat's historical fortifications of 1490 (`walls`: 0..3 and `wallsSource`) from evidence
// (curated Italian and world surveys, Wikidata CC0, Wikipedia CC BY-SA 4.0, Buringh 1500 CC0) and documented
// regional rules of thumb where site-specific evidence is absent.
//
// Usage:
//   npm run content:walls                 (uses cached build/walls/wikidata.json and wikipedia.json)
//   npm run content:walls -- --fetch      (re-fetches Wikidata and Wikipedia caches first)
//   npm run content:walls -- --fetch-wiki (fetches Wikipedia intro cache for seats without Wikidata/curated hits)
//   npm run content:walls -- --dry-run    (computes stats and review list without editing province JSONs)

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CONTENT_DIR, ROOT } from "../map/paths.ts";

const CACHE_DIR = join(ROOT, "build/walls");
const WIKIDATA_CACHE = join(CACHE_DIR, "wikidata.json");
const WIKIPEDIA_CACHE = join(CACHE_DIR, "wikipedia.json");
const BURINGH_PATH = join(ROOT, "data/raw/places/buringh-eup.tab");
const CURATED_PATH = join(ROOT, "data/walls/curated.json");
const SOURCES_PATH = join(ROOT, "data/walls/sources.json");
const CREDITS_PATH = join(ROOT, "data/walls/CREDITS.md");
const REVIEW_PATH = join(ROOT, "out/walls-review.md");

const USER_AGENT = "Portolan/0.1 (grand strategy game; historical 1490 walls)";

interface WikidataItem {
  qid: string;
  label: string;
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

interface BuringhCity {
  city: string;
  country: string;
  lon: number;
  lat: number;
  popK: number;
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
  basis: "evidence" | "rule";
  detail: string;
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

function loadBuringh1500(): BuringhCity[] {
  if (!existsSync(BURINGH_PATH)) return [];
  const lines = readFileSync(BURINGH_PATH, "utf8").split("\n");
  const out: BuringhCity[] = [];
  for (let i = 1; i < lines.length; i++) {
    const cols = lines[i]!.split("\t");
    if (cols.length < 10) continue;
    if (cols[8] !== "1500.0") continue;
    const popK = parseFloat(cols[9]!);
    if (!Number.isFinite(popK) || popK <= 0) continue;
    const unq = (s: string) => s.replace(/^"|"$/g, "");
    const lat = parseFloat(unq(cols[5]!).replace(",", "."));
    const lon = parseFloat(unq(cols[6]!).replace(",", "."));
    if (!Number.isFinite(lat) || !Number.isFinite(lon)) continue;
    out.push({ city: unq(cols[0]!), country: unq(cols[3]!), lon, lat, popK });
  }
  return out;
}

function loadAllCounties(): {
  records: CountyRecord[];
  provincesByFile: Map<string, ProvinceJson>;
  nations: Map<string, NationFile>;
  capitals: Set<string>;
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
  const capitals = new Set([...nations.values()].map((n) => n.capital));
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
  return { records, provincesByFile, nations, capitals };
}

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
const SE_ASIA_MAINLAND = new Set([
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
]);
const SE_ASIA_MARITIME = new Set([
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
const WALLED_AFRICA_STATES = new Set([
  "kano",
  "katsina",
  "zazzau",
  "benin",
  "oyo",
  "ife",
  "bornu",
  "songhai",
  "mali",
  "kilwa",
  "mombasa",
  "malindi",
  "pate",
  "torwa",
  "mutapa",
]);
const SWAHILI_STATES = new Set(["kilwa", "mombasa", "malindi", "pate"]);
const SHONA_STATES = new Set(["torwa", "mutapa"]);
const SAHEL_STATES = new Set(["songhai", "mali"]);
const PALISADED_NA_STATES = new Set(["iroquois", "plaquemine", "caddo"]);
const MAORI_PA_COUNTIES = new Set([
  "northland",
  "auckland",
  "waikato",
  "bay-of-plenty",
  "east-coast",
  "taranaki",
  "manawatu-whanganui",
  "wellington",
  "top-of-the-south",
]);

function isItalianGeo(lon: number, lat: number, holder: string | null): boolean {
  if (lon >= 6.6 && lon <= 18.8 && lat >= 36.5 && lat <= 46.3) {
    if (holder && (ITALIAN_STATES.has(holder) || holder === "aragon" || holder === "austria")) {
      // Exclude mainland Aragon (Spain), Savoy's transalpine Vaud/Savoy, and inner Austria north/east of Italy
      if (holder === "aragon" && lon < 8.0) return false;
      if (holder === "savoy" && lat > 45.95) return false;
      if (holder === "austria" && (lat > 46.2 || lon > 13.95)) return false;
      return true;
    }
  }
  return false;
}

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
  if (SE_ASIA_MAINLAND.has(h) || SE_ASIA_MARITIME.has(h)) return "Southeast Asia";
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
  "free_imperial_city",
  "free_imperial_city_all",
  "fortress_pre1490",
  "pre1490_fort",
  "defensive_wall_pre1490",
  "fortification_pre1490",
]);

const CITADEL_KINDS = new Set(["citadel", "kremlin", "detinets", "alcazaba"]);
const MEDIEVAL_CLASS_KINDS = new Set([
  "free_imperial_city_all",
  "free_imperial_city",
  "detinets",
  "alcazaba",
  "chinese_wall",
]);
const MEDIEVAL_LABEL_RX =
  /\b(medieval|middle ages|byzantine|romanesque|gothic|almohad|almoravid|marinid|abbasid|ayyubid|mamluk|seljuk|hafsid|zayyanid|nasrid|ming|song|tang|yuan|carolingian|norman|crusader|templars?|teutonic|barbarossa|philippe auguste|charles v|visconti|scaliger|piast|lusignan|1[0-4]th|15th)\b/i;
const EXCLUDED_LABEL_RX =
  /\b(acropolis|oppidum|hillfort|hill fort|cyclopean|pagoda tree|archaeological|excavations?|sagalassos|antioch in pisidia|laodikeia|cyrene|mycenae|tiryns|pallantion|cadmeia|elymian|punic|gallo-roman|celtic|bronze age|iron age|neolithic|star fort|vauban|world war|wwii|ww2|bunker|battery|colonial|presidio|maginot|atlantic wall|berlin wall|16th|17th|18th|19th|20th|hadrian|antonine|offa|danewirke|valdemarsmuren|limes|great wall|sirou|ansi city|saint-jean-d.acre)\b/i;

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

const BURINGH_ALIASES: Record<string, string> = {
  ghent: "gent",
  copenhagen: "kobenhaven",
  brussels: "bruxelles",
  cologne: "koeln",
  nuremberg: "nuernberg",
  prague: "praha",
  vienna: "wien",
  florence: "firenze",
  venice: "venezia",
  naples: "napoli",
  rome: "roma",
  milan: "milano",
  turin: "torino",
  genoa: "genova",
  syracuse: "siracusa",
  lisbon: "lisboa",
  seville: "sevilla",
  antwerp: "antwerpen",
  bruges: "brugge",
  munich: "muenchen",
  hanover: "hannover",
  brunswick: "braunschweig",
  geneva: "geneve",
  lucerne: "luzern",
  zurich: "zuerich",
  krakow: "cracow",
  warsaw: "warszawa",
  thessaloniki: "salonika",
  athens: "athina",
  patras: "patrai",
  corinth: "korinthos",
  serres: "serrai",
  tver: "kalinin",
  samara: "kujbysev",
  rodoscuk: "tekirdag",
  chisinau: "kisinev",
  tighina: "bendery",
  hadjibey: "odessa",
  nauplia: "nafplion",
  lipetsk: "lipeck",
  polotsk: "polock",
  yelets: "elec",
  iziaslav: "izjaslav",
  kremenets: "kremenec",
  rivne: "rovno",
  barysaw: "borisov",
  iasi: "iasa",
  xativa: "jativa",
  nakhchivan: "nahicevan",
  astrakhan: "astrakan",
  soroca: "soroki",
  chernivtsi: "cernovtsy",
  trikala: "trikkala",
  jena: "iena",
  tarki: "mahackala",
  girona: "gerona",
  lleida: "lerida",
  chios: "khios",
};

function placeNameMatches(countyName: string, otherName: string): boolean {
  const cn = normalizePlaceName(countyName);
  const on = normalizePlaceName(otherName);
  if (!cn || !on) return false;
  const cnAlias = BURINGH_ALIASES[cn] ? normalizePlaceName(BURINGH_ALIASES[cn]!) : cn;
  if (cn === on || cnAlias === on) return true;
  if (cn.length >= 4 && (on.startsWith(cn + " ") || on.endsWith(" " + cn) || on.includes(" " + cn + " "))) return true;
  if (cnAlias.length >= 4 && (on.startsWith(cnAlias + " ") || on.endsWith(" " + cnAlias) || on.includes(" " + cnAlias + " "))) return true;
  if (on.length >= 4 && (cn.startsWith(on + " ") || cn.endsWith(" " + on))) return true;
  return false;
}

function matchBuringh(county: CountyJson, buringhGrid: Map<string, BuringhCity[]>): BuringhCity | null {
  const cands = queryGrid(buringhGrid, county.seat[0], county.seat[1], 35);
  if (cands.length === 0) return null;
  // 1. Prefer an explicit name match (handles e.g. Ghent -> Gent, Frankfurt -> Frankfurt am Main over Frankenthal)
  const byName = cands.find((x) => placeNameMatches(county.name, x.item.city));
  if (byName) return byName.item;
  // 2. Otherwise only accept a city sitting right on the county seat (<= 2.5 km, e.g. Devon -> Exeter, Breisgau -> Freiburg)
  const exactSeat = cands.find((x) => x.km <= 2.5);
  return exactSeat ? exactSeat.item : null;
}

function filterWikidataItems(raw: WikidataItem[]): WikidataItem[] {
  return raw.filter((it) => {
    if (it.dem !== null && it.dem < 1490) return false;
    if (it.label && EXCLUDED_LABEL_RX.test(it.label)) return false;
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
    // Undated items count only if plainly medieval by class or label
    if (goodKinds.some((k) => MEDIEVAL_CLASS_KINDS.has(k))) return true;
    if (it.label && MEDIEVAL_LABEL_RX.test(it.label)) return true;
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

function decideCounty(
  rec: CountyRecord,
  curated: Record<string, CuratedEntry>,
  wdGrid: Map<string, WikidataItem[]>,
  wikiHits: Record<string, WikiHit>,
  buringhGrid: Map<string, BuringhCity[]>,
  capitals: Set<string>,
): Decision {
  const { continent, province, county, nation, region } = rec;
  const h = province.holder;
  const isNationCap = capitals.has(county.id);
  const isProvCap = province.capital === county.id;

  // 1. Hand-checked curated survey (all Italian seats + sourced world citadels & key seats)
  const cur = curated[county.id];
  if (cur) {
    return { walls: cur.walls, source: cur.source, basis: "evidence", detail: "curated" };
  }

  // Buringh 1500 match (prefer name match within 35 km, else exact seat within 2.5 km)
  const buringh = matchBuringh(county, buringhGrid);
  const buringhNote = buringh ? `; Buringh 1500: ${buringh.city} ${buringh.popK}k (CC0)` : "";

  // Colonial / unwalled-tradition guard: require explicit pre-1490 inception date on Wikidata items
  const strictPre1490 =
    continent === "north-america" ||
    continent === "south-america" ||
    continent === "oceania" ||
    region === "Japan" ||
    region === "Nomad & Unowned Lands" ||
    !h ||
    (continent === "africa" && !MAGHREB_STATES.has(h) && h !== "mamluks" && h !== "portugal" && !WALLED_AFRICA_STATES.has(h));

  // 2. Wikidata fortification evidence (within 4 km, or up to 12 km only if label names the county)
  const wdNear =
    region === "Japan"
      ? []
      : queryGrid(wdGrid, county.seat[0], county.seat[1], 12).filter(({ item, km }) => {
          const goodKinds = item.kinds.filter((k) => VALID_WIKIDATA_KINDS.has(k));
          if (goodKinds.length === 1 && goodKinds[0] === "ksar" && region !== "Maghreb") return false;
          if (strictPre1490 && (item.inc === null || item.inc < 500 || item.inc > 1490)) return false;
          if (km > 4.0 && !(item.label && placeNameMatches(county.name, item.label))) return false;
          return true;
        });

  if (wdNear.length > 0) {
    const isVillageKsar = (it: WikidataItem) =>
      region === "Maghreb" && it.kinds.every((k) => k === "ksar" || k === "fortified_town");
    const nonKsarNear = wdNear.filter((x) => !isVillageKsar(x.item));
    const best = (nonKsarNear[0] ?? wdNear[0]!).item;
    const allKinds = new Set(wdNear.flatMap((x) => x.item.kinds.filter((k) => VALID_WIKIDATA_KINDS.has(k))));
    const isFreeImperial = allKinds.has("free_imperial_city") || allKinds.has("free_imperial_city_all");
    const hasCitadelKind = nonKsarNear.some((x) => x.item.kinds.some((k) => CITADEL_KINDS.has(k)));
    const datedCitadel = nonKsarNear.find(
      (x) =>
        x.item.kinds.some((k) => CITADEL_KINDS.has(k)) &&
        x.item.inc !== null &&
        x.item.inc >= 900 &&
        x.item.inc <= 1490,
    );

    let level = 1;
    // Level 3 only for explicitly dated pre-1490 citadels/kremlins/alcazabas at great capitals/cities (never Italian outside curated)
    const majorForCitadel = (buringh && buringh.popK >= 25) || isNationCap;
    const notTinyEuropean = !buringh || buringh.popK >= 5;
    if (datedCitadel && majorForCitadel && region !== "Italy") {
      level = 3;
    } else if (
      nonKsarNear.length > 0 &&
      (isFreeImperial ||
        (buringh && buringh.popK >= 8) ||
        (isNationCap && nation?.government.form !== "tribal") ||
        (nonKsarNear.length >= 3 && notTinyEuropean) ||
        (hasCitadelKind && (isProvCap || county.slots >= 6) && notTinyEuropean) ||
        (isProvCap && county.slots >= 7 && region !== "Ottoman Lands" && notTinyEuropean) ||
        (region === "Ming China" && (isProvCap || county.pop >= 300_000)))
    ) {
      level = 2;
    }
    const chosenItem = level === 3 && datedCitadel ? datedCitadel.item : best;
    const label = chosenItem.label || chosenItem.kinds.find((k) => VALID_WIKIDATA_KINDS.has(k))!.replace(/_/g, " ");
    const datePart = chosenItem.inc !== null ? `, built ${chosenItem.inc}` : "";
    const extraCount = wdNear.length > 1 ? ` (+${wdNear.length - 1} nearby)` : "";
    return {
      walls: level,
      source: `Wikidata (CC0): ${label} (${chosenItem.qid}${datePart})${extraCount}${buringhNote}`,
      basis: "evidence",
      detail: "wikidata",
    };
  }

  // 3. Wikipedia intro evidence (coordinate-verified, pre-1490 filtered)
  const wiki = wikiHits[county.id];
  if (wiki && !strictPre1490) {
    let level = 1;
    if (
      (buringh && buringh.popK >= 8) ||
      (isNationCap && nation?.government.form !== "tribal") ||
      (isProvCap && county.slots >= 7 && region !== "Ottoman Lands") ||
      /free imperial city/i.test(wiki.match)
    ) {
      level = 2;
    }
    return {
      walls: level,
      source: `Wikipedia (CC BY-SA 4.0): ${wiki.title} ("${wiki.match}")${buringhNote}`,
      basis: "evidence",
      detail: "wikipedia",
    };
  }

  // 4. Regional rules of thumb (explicitly marked `rule (...)`)
  if (!h || !nation) {
    if (MAORI_PA_COUNTIES.has(county.id)) {
      return {
        walls: 1,
        source: "rule (Oceania): Māori pā earthwork and palisade villages (Anderson et al., Tangata Whenua)",
        basis: "rule",
        detail: "oceania-pa",
      };
    }
    return {
      walls: 0,
      source: "rule (stateless/unowned): no urban wall circuits in 1490",
      basis: "rule",
      detail: "unowned",
    };
  }

  // Nomadic / steppe states
  if (region === "Nomad & Unowned Lands") {
    return {
      walls: 0,
      source: "rule (nomad/steppe): pastoral nomadic or steppe lands without walled towns",
      basis: "rule",
      detail: "nomad",
    };
  }

  // Venetian & Latin East (maritime strongholds)
  if (region === "Venetian & Latin East") {
    return {
      walls: 1,
      source: "rule (Venetian/Latin East): fortified Mediterranean maritime stronghold",
      basis: "rule",
      detail: "latin-east",
    };
  }

  // Italy fallback (every Italian seat should be in curated.json, but keep a clear rule if any slips outside)
  if (region === "Italy") {
    return {
      walls: 1,
      source: `rule (Italy): communal terra murata walled town (Settia, Proteggere e dominare)${buringhNote}`,
      basis: "rule",
      detail: "italy",
    };
  }

  // HRE & Central Europe
  if (region === "HRE & Central Europe") {
    if ((buringh && buringh.popK >= 8) || isNationCap || (isProvCap && county.slots >= 7)) {
      return {
        walls: 2,
        source: `rule (HRE/Central Europe): major chartered or imperial city with stone walls (Isenmann)${buringhNote}`,
        basis: "rule",
        detail: "hre-stone",
      };
    }
    if (isProvCap || (buringh && buringh.popK >= 2) || (county.slots >= 4 && county.terrain !== "mountains" && county.terrain !== "marsh" && county.pop >= 10_000)) {
      return {
        walls: 1,
        source: `rule (HRE/Central Europe): town with town rights / Stadtrecht walls (Isenmann)${buringhNote}`,
        basis: "rule",
        detail: "hre-town",
      };
    }
    return {
      walls: 0,
      source: "rule (HRE/Central Europe): rural or Alpine district without a walled county seat",
      basis: "rule",
      detail: "hre-open",
    };
  }

  // France & Iberia
  if (region === "France & Iberia") {
    if ((buringh && buringh.popK >= 8) || isNationCap || (isProvCap && county.slots >= 7)) {
      return {
        walls: 2,
        source: `rule (France/Iberia): major chartered city with stone walls (Nicholas; Tracy)${buringhNote}`,
        basis: "rule",
        detail: "west-stone",
      };
    }
    if ((isProvCap && county.pop >= 5_000) || (buringh && buringh.popK >= 2) || (county.slots >= 5 && county.pop >= 5_000) || county.pop >= 50_000) {
      return {
        walls: 1,
        source: `rule (France/Iberia): chartered town with town walls (Nicholas; Tracy)${buringhNote}`,
        basis: "rule",
        detail: "west-town",
      };
    }
    return {
      walls: 0,
      source: "rule (France/Iberia): rural or mountain district without a walled seat",
      basis: "rule",
      detail: "west-open",
    };
  }

  // Britain & Ireland
  if (region === "Britain & Ireland") {
    if (IRISH_STATES.has(h)) {
      if (buringh && buringh.popK >= 3) {
        return {
          walls: 1,
          source: `rule (Ireland): Anglo-Norman walled port or borough${buringhNote}`,
          basis: "rule",
          detail: "ireland-port",
        };
      }
      return {
        walls: 0,
        source: "rule (Gaelic Ireland): unwalled Gaelic lordship (tower houses rather than town walls)",
        basis: "rule",
        detail: "ireland-open",
      };
    }
    if ((buringh && buringh.popK >= 10) || isNationCap) {
      return {
        walls: 2,
        source: `rule (Britain): major walled royal borough (Creighton & Higham)${buringhNote}`,
        basis: "rule",
        detail: "britain-stone",
      };
    }
    if ((buringh && buringh.popK >= 3) || (isProvCap && county.slots >= 6)) {
      return {
        walls: 1,
        source: `rule (Britain): chartered royal borough with town walls (Creighton & Higham)${buringhNote}`,
        basis: "rule",
        detail: "britain-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Britain): unwalled market town under royal peace (Creighton & Higham)",
      basis: "rule",
      detail: "britain-open",
    };
  }

  // Scandinavia
  if (region === "Scandinavia") {
    if (isNationCap || (buringh && buringh.popK >= 8)) {
      return {
        walls: 2,
        source: `rule (Scandinavia): fortified royal capital or Hanseatic port${buringhNote}`,
        basis: "rule",
        detail: "scand-stone",
      };
    }
    if (buringh && buringh.popK >= 3 && county.port) {
      return {
        walls: 1,
        source: `rule (Scandinavia): fortified coastal borough${buringhNote}`,
        basis: "rule",
        detail: "scand-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Scandinavia): unwalled northern town or rural district",
      basis: "rule",
      detail: "scand-open",
    };
  }

  // Poland, Hungary & Eastern Europe
  if (region === "Poland, Hungary & Eastern Europe") {
    const isPolHun = h === "poland" || h === "hungary";
    if ((buringh && buringh.popK >= 8) || isNationCap || (isPolHun && isProvCap && county.slots >= 7)) {
      return {
        walls: 2,
        source: `rule (Eastern Europe): major royal or regional walled city${buringhNote}`,
        basis: "rule",
        detail: "east-stone",
      };
    }
    if ((isPolHun && (isProvCap || (buringh && buringh.popK >= 2) || county.slots >= 5)) || (!isPolHun && (isProvCap || county.slots >= 6))) {
      return {
        walls: 1,
        source: `rule (Eastern Europe): chartered town or earthen-and-timber frontier ramparts${buringhNote}`,
        basis: "rule",
        detail: "east-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Eastern Europe): unwalled rural, forest or steppe district",
      basis: "rule",
      detail: "east-open",
    };
  }

  // Rus'
  if (region === "Rus'") {
    if ((buringh && buringh.popK >= 10) || isNationCap) {
      return {
        walls: 2,
        source: `rule (Rus'): major principality capital with stone or timber kremlin (Martin)${buringhNote}`,
        basis: "rule",
        detail: "rus-stone",
      };
    }
    if ((isProvCap || county.slots >= 5 || county.pop >= 40_000) && county.seat[1] <= 60.5) {
      return {
        walls: 1,
        source: `rule (Rus'): timber-and-earth ostrog / detinets enclosure (Martin)${buringhNote}`,
        basis: "rule",
        detail: "rus-ostrog",
      };
    }
    return {
      walls: 0,
      source: "rule (Rus'): unwalled northern forest or frontier settlement",
      basis: "rule",
      detail: "rus-open",
    };
  }

  // Ottoman Lands (Pax Ottomanica: mostly unwalled interior apart from evidenced Byzantine circuits & frontier seats)
  if (region === "Ottoman Lands") {
    if (isProvCap && county.slots >= 7) {
      return {
        walls: 1,
        source: "rule (Ottoman lands): major provincial administrative seat with retained medieval walls (Faroqhi)",
        basis: "rule",
        detail: "ottoman-major",
      };
    }
    return {
      walls: 0,
      source: "rule (Ottoman lands): open Anatolian or Balkan town under Ottoman peace (Faroqhi; İnalcık)",
      basis: "rule",
      detail: "ottoman-open",
    };
  }

  // Ming China
  if (region === "Ming China") {
    if (county.terrain === "steppe" || county.terrain === "jungle") {
      return {
        walls: 0,
        source: "rule (Ming China): peripheral steppe or tropical tusi frontier without a Ming walled county seat",
        basis: "rule",
        detail: "ming-frontier-open",
      };
    }
    if (isProvCap || county.slots >= 9 || county.pop >= 600_000) {
      return {
        walls: 2,
        source: "rule (Ming China): Ming brick-walled prefectural or provincial seat (Sen-dou Chang; Tracy)",
        basis: "rule",
        detail: "ming-fu",
      };
    }
    return {
      walls: 1,
      source: "rule (Ming China): Ming walled county seat / xiancheng (Sen-dou Chang; Tracy)",
      basis: "rule",
      detail: "ming-xian",
    };
  }

  // Korea
  if (region === "Korea") {
    if (isProvCap || county.port || county.slots >= 6) {
      return {
        walls: 1,
        source: "rule (Joseon Korea): walled provincial or coastal eupseong county fortress",
        basis: "rule",
        detail: "korea-eupseong",
      };
    }
    return {
      walls: 0,
      source: "rule (Joseon Korea): unwalled interior county",
      basis: "rule",
      detail: "korea-open",
    };
  }

  // Japan (Sengoku 1490: open towns, mountain yamajiro castles)
  if (region === "Japan") {
    return {
      walls: 0,
      source: "rule (Sengoku Japan): unwalled town in 1490 (mountain yamajiro castles rather than city walls; Turnbull)",
      basis: "rule",
      detail: "japan-open",
    };
  }

  // Maghreb
  if (region === "Maghreb") {
    const harshTerrain = county.terrain === "desert" || county.terrain === "steppe" || county.terrain === "mountains";
    if (isNationCap || (isProvCap && !harshTerrain && county.slots >= 7 && county.pop >= 100_000)) {
      return {
        walls: 2,
        source: "rule (Maghreb): major walled medina and kasbah (Bennison; Raymond)",
        basis: "rule",
        detail: "maghreb-stone",
      };
    }
    if (!harshTerrain && (isProvCap || (county.port && county.slots >= 6) || (county.terrain === "plains" && county.slots >= 7))) {
      return {
        walls: 1,
        source: "rule (Maghreb): walled medina or coastal port (Bennison; Raymond)",
        basis: "rule",
        detail: "maghreb-medina",
      };
    }
    return {
      walls: 0,
      source: "rule (Maghreb): open Saharan, steppe, mountain or rural tribal district without a walled medina",
      basis: "rule",
      detail: "maghreb-open",
    };
  }

  // Egypt & Levant (Mamluks)
  if (region === "Egypt & Levant") {
    if (isProvCap && county.slots >= 7) {
      return {
        walls: 2,
        source: "rule (Egypt/Levant): major Mamluk walled provincial city (Raymond)",
        basis: "rule",
        detail: "mamluk-stone",
      };
    }
    if ((isProvCap || county.slots >= 5 || county.port) && county.terrain !== "desert") {
      return {
        walls: 1,
        source: "rule (Egypt/Levant): walled Mamluk town or port",
        basis: "rule",
        detail: "mamluk-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Egypt/Levant): open rural Nile or desert district",
      basis: "rule",
      detail: "mamluk-open",
    };
  }

  // Persia & Central Asia
  if (region === "Persia & Central Asia") {
    const sparseTerrain =
      county.terrain === "desert" ||
      county.terrain === "mountains" ||
      county.terrain === "steppe" ||
      county.terrain === "marsh";
    if (isNationCap || (isProvCap && !sparseTerrain && (county.slots >= 7 || county.pop >= 150_000))) {
      return {
        walls: 2,
        source: "rule (Persia/Central Asia): major walled oasis or plateau city (Tracy; McChesney)",
        basis: "rule",
        detail: "persia-stone",
      };
    }
    if (
      (isProvCap && county.terrain !== "desert" && county.pop >= 25_000) ||
      (!sparseTerrain && county.pop >= 30_000 && (county.slots >= 5 || county.pop >= 50_000))
    ) {
      return {
        walls: 1,
        source: "rule (Persia/Central Asia): walled mudbrick or stone town (Tracy; McChesney)",
        basis: "rule",
        detail: "persia-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Persia/Central Asia): sparse desert, steppe or high mountain district without town walls",
      basis: "rule",
      detail: "persia-open",
    };
  }

  // Arabia
  if (region === "Arabia") {
    if (isNationCap || (isProvCap && (county.port || county.slots >= 5))) {
      return {
        walls: 1,
        source: "rule (Arabia): walled Yemeni highland, Hejazi or coastal trade town",
        basis: "rule",
        detail: "arabia-town",
      };
    }
    return {
      walls: 0,
      source: "rule (Arabia): open desert or pastoral tribal district",
      basis: "rule",
      detail: "arabia-open",
    };
  }

  // Tibet
  if (region === "Tibet") {
    if (isNationCap || (isProvCap && county.slots >= 5)) {
      return {
        walls: 1,
        source: "rule (Tibet): fortified dzong administrative seat",
        basis: "rule",
        detail: "tibet-dzong",
      };
    }
    return {
      walls: 0,
      source: "rule (Tibet): unwalled highland valley or pastoral district",
      basis: "rule",
      detail: "tibet-open",
    };
  }

  // India & South Asia
  if (region === "India & South Asia") {
    if (isNationCap || (isProvCap && (county.slots >= 8 || county.pop >= 300_000))) {
      return {
        walls: 2,
        source: "rule (India): fortified sultanate or kingdom capital (Nossov)",
        basis: "rule",
        detail: "india-stone",
      };
    }
    if (isProvCap || county.slots >= 6 || county.pop >= 150_000) {
      return {
        walls: 1,
        source: "rule (India): walled regional centre or fort town (Nossov)",
        basis: "rule",
        detail: "india-town",
      };
    }
    return {
      walls: 0,
      source: "rule (India): unwalled rural district",
      basis: "rule",
      detail: "india-open",
    };
  }

  // Southeast Asia
  if (region === "Southeast Asia") {
    if (SE_ASIA_MAINLAND.has(h)) {
      if (isNationCap) {
        return {
          walls: 2,
          source: "rule (Southeast Asia): brick-walled and moated royal capital (Reid)",
          basis: "rule",
          detail: "sea-capital",
        };
      }
      if (isProvCap && county.slots >= 6) {
        return {
          walls: 1,
          source: "rule (Southeast Asia): earthen-rampart and moated regional muang (Reid)",
          basis: "rule",
          detail: "sea-muang",
        };
      }
      return {
        walls: 0,
        source: "rule (Southeast Asia): unwalled rural or highland district (Reid)",
        basis: "rule",
        detail: "sea-open",
      };
    }
    if (isNationCap && county.slots >= 5) {
      return {
        walls: 1,
        source: "rule (Maritime Southeast Asia): palisaded or brick-walled royal kraton port (Reid)",
        basis: "rule",
        detail: "sea-maritime-cap",
      };
    }
    return {
      walls: 0,
      source: "rule (Maritime Southeast Asia): open coastal or island settlement (Reid)",
      basis: "rule",
      detail: "sea-maritime-open",
    };
  }

  // Sub-Saharan Africa (held states)
  if (region === "Sub-Saharan Africa") {
    if (
      WALLED_AFRICA_STATES.has(h) &&
      (isNationCap || isProvCap) &&
      county.terrain !== "desert" &&
      county.terrain !== "steppe"
    ) {
      const ruleSrc = SWAHILI_STATES.has(h)
        ? "rule (Sub-Saharan Africa): Swahili coral-rag stone port town (Connah)"
        : SHONA_STATES.has(h)
          ? "rule (Sub-Saharan Africa): Shona dry-stone enclosure centre (Connah)"
          : SAHEL_STATES.has(h)
            ? "rule (Sub-Saharan Africa): West African mudbrick or tata-walled regional seat (Connah)"
            : "rule (Sub-Saharan Africa): walled Hausa/Kanuri birni or Benin/Yoruba iya earthwork town (Connah)";
      return {
        walls: 1,
        source: ruleSrc,
        basis: "rule",
        detail: "africa-walled",
      };
    }
    return {
      walls: 0,
      source: "rule (Sub-Saharan Africa): unwalled towns, pastoral lands or mobile royal camps in 1490 (Connah)",
      basis: "rule",
      detail: "africa-open",
    };
  }

  // Americas (held states)
  if (region === "Americas") {
    if (PALISADED_NA_STATES.has(h) && (isNationCap || isProvCap)) {
      return {
        walls: 1,
        source: "rule (Eastern Woodlands): palisaded Iroquoian or Mississippian village (Tracy)",
        basis: "rule",
        detail: "americas-palisade",
      };
    }
    return {
      walls: 0,
      source: "rule (Americas): unwalled Mesoamerican, Andean or indigenous settlement in 1490 (Hassig; D'Altroy)",
      basis: "rule",
      detail: "americas-open",
    };
  }

  // Fallback
  return {
    walls: 0,
    source: `rule (${region}): unwalled settlement in 1490`,
    basis: "rule",
    detail: "other-open",
  };
}

async function fetchWikidataCache(): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const queries: [string, string][] = [
    ["city_walls", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["city_walls_p131", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . FILTER NOT EXISTS { ?item wdt:P625 ?own } ?item wdt:P131 ?place . ?place wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["city_gate", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q82117 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["citadel", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q88291 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["fortified_town", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q677678 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["kremlin", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q263274 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["detinets", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q27404 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["kasbah", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q89468 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["alcazaba", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q91717 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["ksar", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q89691 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["medina", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q1128906 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["chinese_wall", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q9306132 . ?item wdt:P625 ?coord . OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["free_imperial_city_all", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57318 . { ?item wdt:P625 ?coord } UNION { ?item wdt:P36/wdt:P625 ?coord } UNION { ?item wdt:P1366/wdt:P625 ?coord } OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["fortress_pre1490", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57831 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["pre1490_fort", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q1785071 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["defensive_wall_pre1490", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57346 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
    ["fortification_pre1490", 'SELECT DISTINCT ?item ?label ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57821 . ?item wdt:P625 ?coord . ?item wdt:P571 ?inc . FILTER(YEAR(?inc) <= 1490) OPTIONAL { ?item wdt:P576 ?dem } OPTIONAL { ?item rdfs:label ?label . FILTER(LANG(?label) = "en") } }'],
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
      const cur = byQid.get(qid);
      if (cur) {
        if (!cur.kinds.includes(kind)) cur.kinds.push(kind);
        if (inc !== null && (cur.inc === null || inc < cur.inc)) cur.inc = inc;
        if (dem !== null && (cur.dem === null || dem > cur.dem)) cur.dem = dem;
        if (!cur.label && label) cur.label = label;
      } else {
        byQid.set(qid, { qid, label, lon: coord[0], lat: coord[1], inc, dem, kinds: [kind] });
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
  // Only check held Old-World/settled seats not already covered by curated or Wikidata
  const targets = records.filter((r) => {
    if (!r.province.holder || curated[r.county.id]) return false;
    if (r.continent === "north-america" || r.continent === "south-america" || r.continent === "oceania") return false;
    if (r.region === "Japan") return false;
    if (queryGrid(wdGrid, r.county.seat[0], r.county.seat[1], 12).length > 0) return false;
    return true;
  });
  console.log(`checking Wikipedia intros for ${targets.length} unmatched held seats...`);
  const wallRx =
    /\b(city walls?|town walls?|walled (?:city|town|medina|settlement|fortress|old town)|fortified (?:city|town|port|capital|settlement)|medieval walls?|roman walls?|byzantine walls?|ming (?:city )?walls?|defensive walls?|stone walls?|ramparts?|citadel|kremlin|kasbah|alcazaba|fortress city|free imperial city)\b/i;
  const post1490Rx = /\b(15\d\d|16\d\d|17\d\d|18\d\d|19\d\d|16th|17th|18th|19th|20th|colonial|vauban|star fort|bastion fort|plantation of ulster)\b/i;
  const pre1490Rx = /\b(roman|byzantine|medieval|middle ages|ancient|ming|song|tang|yuan|almohad|almoravid|marinid|abbasid|ayyubid|mamluk|seljuk|visconti|scaliger|10th|11th|12th|13th|14th|15th|\b[5-9]\d\d\b|1[0-4]\d\d)\b/i;
  const negRx = /\b(unwalled|without walls|never walled|no walls)\b/i;

  type WikiPage = { title?: string; extract?: string; coordinates?: { lon: number; lat: number }[] };
  type WikiResponse = { query?: { pages?: Record<string, WikiPage> } };
  const results: Record<string, WikiHit> = {};
  const BATCH = 20;
  for (let i = 0; i < targets.length; i += BATCH) {
    const batch = targets.slice(i, i + BATCH);
    const titles = [...new Set(batch.map((r) => r.county.name))];
    const url =
      "https://en.wikipedia.org/w/api.php?action=query&prop=extracts|coordinates&exintro=1&explaintext=1&exlimit=20&colimit=50&redirects=1&format=json&titles=" +
      encodeURIComponent(titles.join("|"));
    let json: WikiResponse | null = null;
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        const r = await fetch(url, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(12_000) });
        if (r.ok) {
          json = (await r.json()) as WikiResponse;
          break;
        }
        await new Promise((res) => setTimeout(res, 1500 * (attempt + 1)));
      } catch {
        await new Promise((res) => setTimeout(res, 1500 * (attempt + 1)));
      }
    }
    if (json?.query?.pages) {
      for (const p of Object.values(json.query.pages)) {
        if (!p.extract || !p.coordinates?.length) continue;
        const co = p.coordinates[0]!;
        for (const r of batch) {
          const dist = haversineKm(r.county.seat[0], r.county.seat[1], co.lon, co.lat);
          if (dist > 35) continue;
          const sentences = p.extract.split(/(?<=[.!?])\s+/);
          for (const sent of sentences) {
            const m = sent.match(wallRx);
            if (!m) continue;
            if (post1490Rx.test(sent) && !pre1490Rx.test(sent)) continue;
            if (negRx.test(sent)) continue;
            results[r.county.id] = {
              title: p.title ?? r.county.name,
              match: m[0],
              sentence: sent.slice(0, 220),
              distKm: Math.round(dist * 10) / 10,
            };
            break;
          }
        }
      }
    }
    if ((i / BATCH) % 20 === 0) {
      console.log(`  wiki progress: ${i}/${targets.length}, matches: ${Object.keys(results).length}`);
    }
    await new Promise((res) => setTimeout(res, 200));
  }
  writeFileSync(WIKIPEDIA_CACHE, JSON.stringify(results, null, 2) + "\n");
  console.log(`saved ${Object.keys(results).length} Wikipedia matches to ${WIKIPEDIA_CACHE}`);
}

function writeCredits(): void {
  const sources = JSON.parse(readFileSync(SOURCES_PATH, "utf8")) as {
    note: string;
    datasets: { title: string; url: string; author: string; license: string; use: string }[];
    regionalRules: { region: string; summary: string; reference: string }[];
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
  lines.push("", "## Regional Rules of Thumb", "");
  for (const r of sources.regionalRules) {
    lines.push(`- **${r.region}:** ${r.summary}`);
    lines.push(`  - Reference: ${r.reference}`);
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

  const { records, provincesByFile, capitals } = loadAllCounties();
  const curatedFile = JSON.parse(readFileSync(CURATED_PATH, "utf8")) as { counties: Record<string, CuratedEntry> };
  const curated = curatedFile.counties;

  // Verify every curated county id exists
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

  const buringh = loadBuringh1500();
  const buringhGrid = buildGrid(buringh);

  const oldWallsOf = (c: CountyJson): number => {
    if (c.pop >= 1_200_000) return 3;
    if (c.pop >= 250_000 || capitals.has(c.id)) return 2;
    if (c.pop >= 75_000) return 1;
    return 0;
  };

  interface Row {
    rec: CountyRecord;
    oldW: number;
    dec: Decision;
  }
  const rows: Row[] = [];
  for (const rec of records) {
    const dec = decideCounty(rec, curated, wdGrid, wikiHits, buringhGrid, capitals);
    const oldW = oldWallsOf(rec.county);
    rows.push({ rec, oldW, dec });
  }

  // Write updated province JSONs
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
    "# Historical Walls of 1490 — Worldwide Review List",
    "",
    `Total counties: ${rows.length}. Generated by \`scripts/content/walls.ts\`.`,
    "",
    "## Summary by Region",
    "",
    "| Region | Total | w0 | w1 | w2 | w3 | Evidence | Rule | Changed vs old rule (+up / -down) |",
    "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
  ];

  let totW = [0, 0, 0, 0];
  let totEv = 0;
  let totRule = 0;
  let totChanged = 0;
  let totUp = 0;
  let totDown = 0;

  for (const reg of regions) {
    const list = byRegion.get(reg)!;
    const w = [0, 0, 0, 0];
    let ev = 0;
    let rule = 0;
    let ch = 0;
    let up = 0;
    let down = 0;
    for (const r of list) {
      w[r.dec.walls]!++;
      totW[r.dec.walls]!++;
      if (r.dec.basis === "evidence") {
        ev++;
        totEv++;
      } else {
        rule++;
        totRule++;
      }
      if (r.dec.walls !== r.oldW) {
        ch++;
        totChanged++;
        if (r.dec.walls > r.oldW) {
          up++;
          totUp++;
        } else {
          down++;
          totDown++;
        }
      }
    }
    reviewLines.push(`| ${reg} | ${list.length} | ${w[0]} | ${w[1]} | ${w[2]} | ${w[3]} | ${ev} | ${rule} | ${ch} (+${up} / -${down}) |`);
  }
  reviewLines.push(
    `| **World Total** | **${rows.length}** | **${totW[0]}** | **${totW[1]}** | **${totW[2]}** | **${totW[3]}** | **${totEv}** | **${totRule}** | **${totChanged} (+${totUp} / -${totDown})** |`,
    "",
  );

  // Changed counties section
  reviewLines.push("## Counties Changed from the Old Population Rule", "");
  for (const reg of regions) {
    const changed = byRegion.get(reg)!.filter((r) => r.dec.walls !== r.oldW);
    if (changed.length === 0) continue;
    reviewLines.push(`### ${reg} (${changed.length} changed)`, "");
    for (const r of changed) {
      reviewLines.push(
        `- \`${r.rec.county.id}\` (${r.rec.county.name}, ${r.rec.province.holder ?? "unowned"}): ${r.oldW} -> ${r.dec.walls} — ${r.dec.source}`,
      );
    }
    reviewLines.push("");
  }

  // Full county-by-county scan list grouped by region
  reviewLines.push("## Every County by Region", "");
  for (const reg of regions) {
    const list = byRegion.get(reg)!.sort((a, b) => a.rec.county.id.localeCompare(b.rec.county.id));
    reviewLines.push(`### ${reg} (${list.length})`, "");
    for (const r of list) {
      const ch = r.dec.walls !== r.oldW ? ` [was ${r.oldW}]` : "";
      reviewLines.push(
        `- \`${r.rec.county.id}\` | ${r.rec.county.name} | w=${r.dec.walls}${ch} | ${r.dec.basis} | ${r.dec.source}`,
      );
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
