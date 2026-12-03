// Evidence-based fortifications of 1490 for each of Italy's 459 small towns (data/places/places-1490.json, `walls`
// section; compiled into godot/data/map/places.bin.zst by `npm run places:build`).
//
// Wall levels (strictly from historical evidence of what stood in 1490; never inferred from size, rank, hill or see):
//   0    open (no town wall circuit; a castle alone does not make the town walled)
//   1    simple circuit (earthen, palisade, or plain masonry ring, as in most castelli and terre murate)
//   2    masonry circuit with towers and gates
//   3    circuit with a rocca or citadel in it
//   null none found yet (encoded as 255 in places.bin)
//
// Usage:
//   npm run places:walls                 (uses cached build/places/walls-wikidata.json and walls-wikipedia.json)
//   npm run places:walls -- --fetch      (re-fetches Wikidata and Wikipedia caches first)
//   npm run places:walls -- --fetch-wd   (re-fetches Wikidata cache only)
//   npm run places:walls -- --fetch-wiki (re-fetches Wikipedia cache only)
//   npm run places:walls -- --dry-run    (computes stats and writes out/small-walls-review.md without editing places-1490.json)

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../map/paths.ts";
import { type CountyReview, HAND, REVIEW } from "./build.ts";
import { normal } from "./rules.ts";

const CACHE_DIR = join(ROOT, "build/places");
const WIKIDATA_CACHE = join(CACHE_DIR, "walls-wikidata.json");
const WIKIPEDIA_CACHE = join(CACHE_DIR, "walls-wikipedia.json");
const REVIEW_OUT = join(ROOT, "out/small-walls-review.md");

const USER_AGENT = "Portolan/0.1 (https://github.com/portolan; historical 1490 Italian town walls research)";

export type WallLevel = 0 | 1 | 2 | 3 | null;

export interface HandWallEntry {
  name: string;
  county: string;
  walls: WallLevel;
  wallsSource: string;
  note?: string;
  hand?: boolean;
}

interface HandFile {
  about: string;
  sources: Record<string, string>;
  sees: unknown[];
  later: unknown[];
  names: { name: string; at?: [number, number]; county?: string; as: string; source: string; note?: string }[];
  fixes: unknown[];
  seats: unknown[];
  counties: unknown[];
  walls?: HandWallEntry[];
}

interface TownTarget {
  county: string;
  countyName: string;
  region: string;
  name1490: string;
  keyName: string; // GeoNames name as used in places-1490.json
  lon: number;
  lat: number;
}

export interface WikidataWallItem {
  qid: string;
  labelIt: string;
  labelEn: string;
  lon: number;
  lat: number;
  inc: number | null;
  dem: number | null;
  kinds: string[];
}

export interface WikiTownCache {
  key: string;
  county: string;
  keyName: string;
  name1490: string;
  wikiTitle: string | null;
  wikiLang: "it" | "en" | "fr" | null;
  distKm: number | null;
  militarySection: string;
  muraTitle: string | null;
  muraExtract: string;
  snippets: string[];
}

// Historical/geographic Italian regions for reporting (covering all 167 counties in Italy's places region).
const COUNTY_REGION: Record<string, string> = {
  // Piedmont & Aosta
  aosta: "Aosta Valley",
  acqui: "Piedmont", alba: "Piedmont", alessandria: "Piedmont", asti: "Piedmont", biella: "Piedmont",
  "casale-monferrato": "Piedmont", cuneo: "Piedmont", ivrea: "Piedmont", mondovi: "Piedmont",
  novara: "Piedmont", ossola: "Piedmont", pinerolo: "Piedmont", saluzzo: "Piedmont", susa: "Piedmont",
  turin: "Piedmont", vercelli: "Piedmont",
  // Liguria
  chiavari: "Liguria", genoa: "Liguria", imperia: "Liguria", "la-spezia": "Liguria", savona: "Liguria",
  // Nice & Provence
  nice: "Nice & Provence", grasse: "Nice & Provence", briancon: "Nice & Provence",
  // Lombardy & Ticino
  bergamo: "Lombardy", brescia: "Lombardy", como: "Lombardy", crema: "Lombardy", cremona: "Lombardy",
  garda: "Lombardy", lecco: "Lombardy", lodi: "Lombardy", lomellina: "Lombardy", mantua: "Lombardy",
  milan: "Lombardy", pavia: "Lombardy", valcamonica: "Lombardy", varese: "Lombardy", lugano: "Lombardy",
  // Trentino
  rovereto: "Trentino", trento: "Trentino",
  // Veneto
  bassano: "Veneto", belluno: "Veneto", legnago: "Veneto", padua: "Veneto", rovigo: "Veneto",
  treviso: "Veneto", venice: "Veneto", verona: "Veneto", vicenza: "Veneto",
  // Friuli & Istria
  gorizia: "Friuli & Istria", koper: "Friuli & Istria", "nova-gorica": "Friuli & Istria",
  pazin: "Friuli & Istria", pordenone: "Friuli & Istria", porec: "Friuli & Istria",
  pula: "Friuli & Istria", trieste: "Friuli & Istria", udine: "Friuli & Istria",
  // Emilia-Romagna
  bologna: "Emilia-Romagna", cesena: "Emilia-Romagna", ferrara: "Emilia-Romagna", forli: "Emilia-Romagna",
  frignano: "Emilia-Romagna", imola: "Emilia-Romagna", modena: "Emilia-Romagna", parma: "Emilia-Romagna",
  piacenza: "Emilia-Romagna", ravenna: "Emilia-Romagna", "reggio-emilia": "Emilia-Romagna",
  rimini: "Emilia-Romagna", "san-marino": "Emilia-Romagna",
  // Tuscany
  amiata: "Tuscany", arezzo: "Tuscany", casentino: "Tuscany", florence: "Tuscany", grosseto: "Tuscany",
  livorno: "Tuscany", lucca: "Tuscany", "massa-carrara": "Tuscany", mugello: "Tuscany",
  piombino: "Tuscany", pisa: "Tuscany", pistoia: "Tuscany", siena: "Tuscany", valdelsa: "Tuscany",
  valdichiana: "Tuscany", volterra: "Tuscany",
  // Umbria
  gubbio: "Umbria", orvieto: "Umbria", perugia: "Umbria", spoleto: "Umbria", terni: "Umbria",
  // Marche
  ancona: "Marche", ascoli: "Marche", camerino: "Marche", fermo: "Marche", macerata: "Marche", urbino: "Marche",
  // Lazio
  castelli: "Lazio", civitavecchia: "Lazio", frosinone: "Lazio", gaeta: "Lazio", latina: "Lazio",
  rieti: "Lazio", rome: "Lazio", sora: "Lazio", tivoli: "Lazio", viterbo: "Lazio",
  // Abruzzo & Molise
  chieti: "Abruzzo & Molise", laquila: "Abruzzo & Molise", marsica: "Abruzzo & Molise",
  pescara: "Abruzzo & Molise", teramo: "Abruzzo & Molise", campobasso: "Abruzzo & Molise", isernia: "Abruzzo & Molise",
  // Campania
  avellino: "Campania", benevento: "Campania", caserta: "Campania", cilento: "Campania",
  naples: "Campania", salerno: "Campania",
  // Apulia
  altamura: "Apulia", bari: "Apulia", barletta: "Apulia", brindisi: "Apulia", dauno: "Apulia",
  foggia: "Apulia", gargano: "Apulia", lecce: "Apulia", taranto: "Apulia",
  // Basilicata
  lagonegro: "Basilicata", matera: "Basilicata", melfi: "Basilicata", potenza: "Basilicata",
  // Calabria
  castrovillari: "Calabria", catanzaro: "Calabria", cosenza: "Calabria", crotone: "Calabria",
  "reggio-calabria": "Calabria", rossano: "Calabria", "vibo-valentia": "Calabria",
  // Sicily
  agrigento: "Sicily", caltanissetta: "Sicily", catania: "Sicily", enna: "Sicily", madonie: "Sicily",
  messina: "Sicily", palermo: "Sicily", ragusa: "Sicily", syracuse: "Sicily", taormina: "Sicily", trapani: "Sicily",
  // Sardinia
  alghero: "Sardinia", cagliari: "Sardinia", gallura: "Sardinia", "medio-campidano": "Sardinia",
  nuoro: "Sardinia", ogliastra: "Sardinia", oristano: "Sardinia", sassari: "Sardinia", sulcis: "Sardinia",
  // Corsica
  ajaccio: "Corsica", bastia: "Corsica", corte: "Corsica", sartene: "Corsica",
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

function townKey(county: string, name: string): string {
  return `${county}|${normal(name)}`;
}

function formatHandJson(hand: HandFile): string {
  const lines: string[] = ["{"];
  lines.push(`  "about": ${JSON.stringify(hand.about)},`);
  lines.push(`  "sources": {`);
  const srcEntries = Object.entries(hand.sources);
  srcEntries.forEach(([k, v], i) => {
    lines.push(`    ${JSON.stringify(k)}: ${JSON.stringify(v)}${i + 1 < srcEntries.length ? "," : ""}`);
  });
  lines.push(`  },`);
  const arrayKeys = ["sees", "later", "names", "fixes", "seats", "counties", "walls"] as const;
  arrayKeys.forEach((key, ki) => {
    const arr = hand[key] ?? [];
    const comma = ki + 1 < arrayKeys.length ? "," : "";
    if (arr.length === 0) {
      lines.push(`  ${JSON.stringify(key)}: []${comma}`);
    } else {
      lines.push(`  ${JSON.stringify(key)}: [`);
      arr.forEach((item, i) => {
        lines.push(`    ${JSON.stringify(item)}${i + 1 < arr.length ? "," : ""}`);
      });
      lines.push(`  ]${comma}`);
    }
  });
  lines.push("}");
  return lines.join("\n") + "\n";
}

function loadTownTargets(hand: HandFile): TownTarget[] {
  const { counties } = JSON.parse(readFileSync(REVIEW, "utf8")) as { counties: CountyReview[] };
  // Map (county, 1490 name) -> GeoNames name for renamed towns
  const origByAs = new Map<string, string>();
  for (const n of hand.names) {
    if (n.county) origByAs.set(townKey(n.county, n.as), n.name);
  }
  const targets: TownTarget[] = [];
  for (const c of counties) {
    const region = COUNTY_REGION[c.id] ?? "Other";
    for (const t of c.towns) {
      const keyName = origByAs.get(townKey(c.id, t.name)) ?? t.name;
      targets.push({
        county: c.id,
        countyName: c.name,
        region,
        name1490: t.name,
        keyName,
        lon: t.lonLat[0],
        lat: t.lonLat[1],
      });
    }
  }
  targets.sort((a, b) => a.county.localeCompare(b.county) || a.keyName.localeCompare(b.keyName));
  return targets;
}

// --- Wikidata SPARQL fetcher (Italy bounding box) -----------------------------------------------------------

async function fetchWikidataCache(): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const labels = `OPTIONAL { ?item rdfs:label ?labelIt . FILTER(LANG(?labelIt) = "it") } OPTIONAL { ?item rdfs:label ?labelEn . FILTER(LANG(?labelEn) = "en") } OPTIONAL { ?item wdt:P571 ?inc } OPTIONAL { ?item wdt:P576 ?dem }`;
  const italyBox = `SERVICE wikibase:box { ?item wdt:P625 ?coord . bd:serviceParam wikibase:cornerSouthWest "Point(6.5 36.5)"^^geo:wktLiteral . bd:serviceParam wikibase:cornerNorthEast "Point(19.0 46.6)"^^geo:wktLiteral . }`;
  const queries: [string, string][] = [
    ["city_walls", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . ?item wdt:P625 ?coord . ${labels} }`],
    [
      "city_walls_p131",
      `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q16748868 . FILTER NOT EXISTS { ?item wdt:P625 ?own } ?item wdt:P131 ?place . ?place wdt:P625 ?coord . ${labels} }`,
    ],
    ["city_gate", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q82117 . ${italyBox} ${labels} }`],
    ["fortified_town", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q677678 . ?item wdt:P625 ?coord . ${labels} }`],
    ["citadel", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31/wdt:P279* wd:Q88291 . ?item wdt:P625 ?coord . ${labels} }`],
    ["fortress", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57831 . ${italyBox} ${labels} }`],
    ["defensive_wall", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q57346 . ${italyBox} ${labels} }`],
    ["castle", `SELECT DISTINCT ?item ?labelIt ?labelEn ?coord ?inc ?dem WHERE { ?item wdt:P31 wd:Q23413 . ${italyBox} ${labels} }`],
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
  const byQid = new Map<string, WikidataWallItem>();

  for (const [kind, q] of queries) {
    console.log(`fetching Wikidata ${kind}...`);
    let json: SparqlResponse | null = null;
    for (let attempt = 0; attempt < 5; attempt++) {
      try {
        const r = await fetch("https://query.wikidata.org/sparql?format=json&query=" + encodeURIComponent(q), {
          headers: { "User-Agent": USER_AGENT, Accept: "application/sparql-results+json" },
          signal: AbortSignal.timeout(60_000),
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
        if (attempt === 4) throw e;
        await new Promise((res) => setTimeout(res, 3000 * (attempt + 1)));
      }
    }
    if (!json) continue;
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
      }
    }
    await new Promise((res) => setTimeout(res, 1500));
  }
  const items = [...byQid.values()].sort((a, b) => a.qid.localeCompare(b.qid));
  writeFileSync(WIKIDATA_CACHE, JSON.stringify(items));
  console.log(`saved ${items.length} Wikidata items to ${WIKIDATA_CACHE}`);
}

// --- Wikipedia fetcher (Italian Wikipedia primary + geosearch fallback + dedicated Mura article) ------------

type WikiPage = {
  missing?: string;
  title?: string;
  extract?: string;
  coordinates?: { lon: number; lat: number }[];
};
type WikiResponse = { query?: { pages?: Record<string, WikiPage>; geosearch?: { title: string; dist: number; lat: number; lon: number }[] } };

async function fetchJsonWithRetry<T>(url: string): Promise<T | null> {
  for (let attempt = 0; attempt < 5; attempt++) {
    try {
      const r = await fetch(url, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(15_000) });
      if (r.ok) {
        const text = await r.text();
        if (text.startsWith("{") || text.startsWith("[")) return JSON.parse(text) as T;
        await new Promise((res) => setTimeout(res, 2500 * (attempt + 1)));
        continue;
      }
      if (r.status === 429 || r.status >= 500) {
        await new Promise((res) => setTimeout(res, 2500 * (attempt + 1)));
        continue;
      }
      return null;
    } catch {
      await new Promise((res) => setTimeout(res, 2500 * (attempt + 1)));
    }
  }
  return null;
}

async function fetchWikiPage(lang: "it" | "en" | "fr", title: string): Promise<WikiPage | null> {
  const url =
    `https://${lang}.wikipedia.org/w/api.php?action=query&prop=extracts|coordinates&explaintext=1&redirects=1&format=json&titles=` +
    encodeURIComponent(title);
  const j = await fetchJsonWithRetry<WikiResponse>(url);
  const pages = j?.query?.pages;
  if (!pages) return null;
  const p = Object.values(pages)[0];
  if (!p || p.missing !== undefined) return null;
  return p;
}

async function geoSearchWiki(lang: "it" | "en" | "fr", lat: number, lon: number): Promise<{ title: string; dist: number; lat: number; lon: number }[]> {
  const url = `https://${lang}.wikipedia.org/w/api.php?action=query&list=geosearch&gscoord=${lat}|${lon}&gsradius=4000&gslimit=10&format=json`;
  const j = await fetchJsonWithRetry<WikiResponse>(url);
  return j?.query?.geosearch ?? [];
}

function extractMilitarySection(text: string): string {
  const sections: string[] = [];
  const headingRx = /^(={2,4})\s*([^=\n]+?)\s*\1\s*$/gm;
  const matches = [...text.matchAll(headingRx)];
  for (let i = 0; i < matches.length; i++) {
    const m = matches[i]!;
    const level = m[1]!.length;
    const heading = m[2]!.trim();
    if (/^(architetture militari|fortificazioni|mura|cinta muraria|porte|difese|castell|rocca)/i.test(heading)) {
      const start = (m.index ?? 0) + m[0].length;
      let end = text.length;
      for (let j = i + 1; j < matches.length; j++) {
        if (matches[j]![1]!.length <= level) {
          end = matches[j]!.index ?? text.length;
          break;
        }
      }
      const body = text.slice(start, end).trim();
      if (body) sections.push(`### ${heading}\n${body.slice(0, 3000)}`);
    }
  }
  return sections.join("\n\n");
}

const SNIPPET_RX =
  /\b(mura|muraria|murarie|murato|murata|murati|murate|cinta|cinte|cerchia|cerchie|bastion|fortific|porte urbiche|porta [A-Z]|torri|torrioni|rocca|cittadella|cassero|castello|fortezza|fossato|palizzata|terra murata|borgo murato|borgo fortificato|senza mura|priva di mura|privo di mura|non ebbe mura|città aperta|borgo aperto|casale aperto|ramparts?|city walls?|town walls?|walled|citadel|fortress|enceinte|remparts?)\b/i;

function extractWallSnippets(text: string): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  const cleaned = text.replace(/\n+/g, "\n");
  for (const para of cleaned.split("\n")) {
    const trimmed = para.trim();
    if (!trimmed || trimmed.startsWith("==")) continue;
    for (const sent of trimmed.split(/(?<=[.!?])\s+/)) {
      const s = sent.trim();
      if (s.length < 15 || s.length > 600) continue;
      if (!SNIPPET_RX.test(s)) continue;
      const k = s.slice(0, 80);
      if (seen.has(k)) continue;
      seen.add(k);
      out.push(s);
      if (out.length >= 25) return out;
    }
  }
  return out;
}

const SKIP_GEO_TITLE = /^(Stazione|Chiesa|Duomo|Cattedrale|Basilica|Palazzo|Ponte|Villa|Teatro|Museo|Santuario|Convento|Abbazia|Torre|Porta|Fontana|Piazza|Via |Monumento|Cimitero|Ospedale|Parco|Fiume|Lago|Monte|Castello|Rocca|Forte|Mura|Casa |Sede |Oratorio |Porto )/i;

// Exact Wikipedia titles for towns whose GeoNames spelling differs or hits a disambiguation page.
const WIKI_TITLE_OVERRIDES: Record<string, { lang: "it" | "en" | "fr"; title: string }> = {
  "alessandria|alessandria": { lang: "it", title: "Alessandria (Italia)" },
  "benevento|sant agata de goti": { lang: "it", title: "Sant'Agata de' Goti" },
  "cilento|teggiano macchiaroli": { lang: "it", title: "Teggiano" },
  "cosenza|paola": { lang: "it", title: "Paola (Italia)" },
  "lecce|castro": { lang: "it", title: "Castro (Puglia)" },
  "lecce|gallipoli": { lang: "it", title: "Gallipoli (Italia)" },
  "madonie|gangi": { lang: "it", title: "Gangi" },
  "massa-carrara|massa": { lang: "it", title: "Massa (Italia)" },
  "pinerolo|villafranca di piemonte": { lang: "it", title: "Villafranca Piemonte" },
  "pisa|cascina": { lang: "it", title: "Cascina (comune)" },
  "reggio-calabria|bagnara calabria": { lang: "it", title: "Bagnara Calabra" },
  "reggio-emilia|correggio": { lang: "it", title: "Correggio (Italia)" },
  "rimini|santarcangelo": { lang: "it", title: "Santarcangelo di Romagna" },
  "rovereto|arco": { lang: "it", title: "Arco (Italia)" },
  "salerno|cava de tirreni": { lang: "it", title: "Cava de' Tirreni" },
  "syracuse|augusta": { lang: "it", title: "Augusta (Italia)" },
  "syracuse|noto": { lang: "it", title: "Noto (Italia)" },
  "trapani|marsala": { lang: "it", title: "Marsala" },
  "grasse|vence": { lang: "fr", title: "Vence" },
  "grasse|grasse": { lang: "fr", title: "Grasse" },
  "grasse|entrevaux": { lang: "fr", title: "Entrevaux" },
  "nice|villefranche sur mer": { lang: "fr", title: "Villefranche-sur-Mer" },
  "bastia|saint florent": { lang: "fr", title: "Saint-Florent (Haute-Corse)" },
  "corte|calvi": { lang: "fr", title: "Calvi (Haute-Corse)" },
  "corte|cervione": { lang: "fr", title: "Cervione" },
};

async function fetchOneTownWiki(t: TownTarget): Promise<WikiTownCache> {
  const key = townKey(t.county, t.keyName);
  const candidates = [t.keyName];
  if (t.name1490 !== t.keyName) candidates.push(t.name1490);
  if (t.keyName.includes(" / ")) candidates.unshift(t.keyName.split(" / ")[0]!.trim());
  if (t.keyName.includes("-Martiri")) candidates.unshift(t.keyName.replace("-Martiri", ""));
  candidates.push(`${t.keyName} (Italia)`);

  let page: WikiPage | null = null;
  let lang: "it" | "en" | "fr" | null = null;
  let distKm: number | null = null;

  const verify = (p: WikiPage | null, allowNoCoord = false): number | null => {
    if (!p?.extract || p.extract.length < 100) return null;
    if (p.coordinates?.length) {
      const co = p.coordinates[0]!;
      const d = haversineKm(t.lon, t.lat, co.lon, co.lat);
      return d <= 15 ? Math.round(d * 10) / 10 : null;
    }
    if (allowNoCoord) return 0;
    return null;
  };

  const ov = WIKI_TITLE_OVERRIDES[key];
  if (ov) {
    const p = await fetchWikiPage(ov.lang, ov.title);
    const d = verify(p, true);
    if (d !== null && p) {
      page = p;
      lang = ov.lang;
      distKm = d;
    }
  }

  if (!page) {
    for (const cand of [...new Set(candidates)]) {
      const p = await fetchWikiPage("it", cand);
      const d = verify(p);
      if (d !== null && p) {
        page = p;
        lang = "it";
        distKm = d;
        break;
      }
    }
  }

  // Fallback: geosearch on it.wikipedia
  if (!page) {
    const geo = await geoSearchWiki("it", t.lat, t.lon);
    const normTargets = [t.keyName, t.name1490].map(normal);
    const ranked = geo
      .filter((g) => !SKIP_GEO_TITLE.test(g.title))
      .sort((a, b) => {
        const aBase = normal(a.title.replace(/\s*\([^)]+\)$/, ""));
        const bBase = normal(b.title.replace(/\s*\([^)]+\)$/, ""));
        const aMatch = normTargets.some((nt) => aBase === nt || aBase.startsWith(nt) || nt.startsWith(aBase)) ? 0 : 1;
        const bMatch = normTargets.some((nt) => bBase === nt || bBase.startsWith(nt) || nt.startsWith(bBase)) ? 0 : 1;
        return aMatch - bMatch || a.dist - b.dist;
      });
    for (const g of ranked.slice(0, 3)) {
      const p = await fetchWikiPage("it", g.title);
      const d = verify(p);
      if (d !== null && p) {
        page = p;
        lang = "it";
        distKm = d;
        break;
      }
    }
  }

  // Fallback for French/Croatian/Slovenian towns if it.wikipedia missed
  if (!page) {
    for (const tryLang of ["en", "fr"] as const) {
      for (const cand of [...new Set(candidates)]) {
        const p = await fetchWikiPage(tryLang, cand);
        const d = verify(p);
        if (d !== null && p) {
          page = p;
          lang = tryLang;
          distKm = d;
          break;
        }
      }
      if (page) break;
    }
  }

  const extract = page?.extract ?? "";
  const militarySection = extractMilitarySection(extract);
  const snippets = extractWallSnippets(extract);

  // Check for a dedicated "Mura di <Title>" article on it.wikipedia (verify coordinates so homonyms like Nicosia, Cyprus are excluded)
  let muraTitle: string | null = null;
  let muraExtract = "";
  if (lang === "it" && page?.title) {
    const base = page.title.replace(/\s*\([^)]+\)$/, "");
    const mp = await fetchWikiPage("it", `Mura di ${base}`);
    const mpCoord = mp?.coordinates?.[0];
    const mpNear = !mpCoord || haversineKm(t.lon, t.lat, mpCoord.lon, mpCoord.lat) <= 20;
    if (mp?.extract && mp.extract.length > 80 && mpNear) {
      muraTitle = mp.title ?? `Mura di ${base}`;
      muraExtract = mp.extract.slice(0, 3500);
    }
  }

  return {
    key,
    county: t.county,
    keyName: t.keyName,
    name1490: t.name1490,
    wikiTitle: page?.title ?? null,
    wikiLang: lang,
    distKm,
    militarySection,
    muraTitle,
    muraExtract,
    snippets,
  };
}

async function fetchWikipediaCache(targets: TownTarget[], onlyMissing = false): Promise<void> {
  mkdirSync(CACHE_DIR, { recursive: true });
  const existing: Record<string, WikiTownCache> = existsSync(WIKIPEDIA_CACHE)
    ? (JSON.parse(readFileSync(WIKIPEDIA_CACHE, "utf8")) as Record<string, WikiTownCache>)
    : {};
  const results: Record<string, WikiTownCache> = { ...existing };
  const toFetch = onlyMissing
    ? targets.filter((t) => {
        const k = townKey(t.county, t.keyName);
        const cur = existing[k];
        if (!cur || !cur.wikiTitle) return true;
        const ov = WIKI_TITLE_OVERRIDES[k];
        if (ov && (cur.wikiTitle !== ov.title || cur.wikiLang !== ov.lang)) return true;
        return false;
      })
    : targets;
  const CONCURRENCY = 2;
  let done = 0;
  let matched = 0;
  let muraCount = 0;
  console.log(`Fetching Wikipedia for ${toFetch.length} towns...`);

  for (let i = 0; i < toFetch.length; i += CONCURRENCY) {
    const slice = toFetch.slice(i, i + CONCURRENCY);
    const batch = await Promise.all(slice.map((t) => fetchOneTownWiki(t)));
    for (const item of batch) {
      results[item.key] = item;
      done++;
      if (item.wikiTitle) matched++;
      if (item.muraTitle) muraCount++;
    }
    if (done % 25 < CONCURRENCY || done === toFetch.length) {
      console.log(`  wiki progress: ${done}/${toFetch.length} (matched: ${matched}, dedicated Mura articles: ${muraCount})`);
    }
    await new Promise((res) => setTimeout(res, 450));
  }
  writeFileSync(WIKIPEDIA_CACHE, JSON.stringify(results, null, 1) + "\n");
  console.log(`saved ${Object.keys(results).length} Wikipedia entries to ${WIKIPEDIA_CACHE}`);
}

// --- Evidence classifier (strictly pre-1490 evidence; NEVER size, rank, hill or see) ------------------------

const CIRCUIT_WD_KINDS = new Set(["city_walls", "city_walls_p131", "city_gate", "fortified_town"]);
const ROCCA_WD_KINDS = new Set(["citadel", "fortress"]);
const EXCLUDE_WD_LABEL =
  /\b(wwii|ww2|prima guerra|seconda guerra|bunker|batteria|caserma|15\d\d|16\d\d|17\d\d|18\d\d|19\d\d|xvi|xvii|xviii|xix|xx|spagnol|vauban|austriac|sabaud.*ottocent|napoleonic)\b/i;

function isPre1490Wikidata(it: WikidataWallItem): boolean {
  if (it.inc !== null && it.inc > 1490) return false;
  if (it.dem !== null && it.dem < 1490) return false;
  const lbl = `${it.labelIt} ${it.labelEn}`;
  if (EXCLUDE_WD_LABEL.test(lbl)) return false;
  return true;
}

const POST_1490_RX =
  /\b(149[1-9]|15\d\d|16\d\d|17\d\d|18\d\d|19\d\d|XVI secolo|XVII secolo|XVIII secolo|XIX secolo|cinquecentesc[ahi]|seicentesc[ahi]|settecentes|ottocentes|Carlo V|Cosimo I|vicer[eé]|bastionat[aeio].{0,30}(15\d\d|XVI|cinquecent))\b/i;
const PRE_1490_RX =
  /\b(medieval[ei]|medioevo|romano|romane|romani|etrusc|bizantin|longobard|normann|svev|angioin|aragon|comunal[ei]|scaliger|visconte|sforzesc|malatestian|estense|gonzag|fiorentin|senes|venezian|genoves|savoi|sabaud|IX secolo|X secolo|XI secolo|XII secolo|XIII secolo|XIV secolo|XV secolo|Duecento|Trecento|Quattrocento|\b(?:[5-9]\d\d|1[0-3]\d\d|14[0-8]\d|1490)\b)/i;
const OPEN_TOWN_RX =
  /\b(senza mura|priva di mura|privo di mura|non ebbe(?: mai)? mura|mai cinta da mura|città aperta|borgo aperto|casale aperto|unwalled|without walls|never walled)\b/i;
const RAZED_PRE1490_RX =
  /\b(mura|cinta|fortificazioni).{0,60}(distrutt[ae]|ras[ae] al suolo|abbattut[ae]|smantellat[ae]|demolit[ae]).{0,40}\b(1[0-3]\d\d|14[0-8]\d|XII|XIII|XIV|XV)\b/i;
const CIRCUIT_TEXT_RX =
  /\b(mura (?:cittadine|urbiche|medievali|comunali|antiche|romane|castellane|difensive|di cinta|perimetrali|del borgo|della città|di |che cing)|cinta muraria|cerchia muraria|cerchia di mura|cinta di mura|cinto da mura|cinta da mura|circondato da mura|circondata da mura|terra murata|borgo murato|borgo fortificato|città murata|mura e porte|porte urbiche|porte cittadine|city walls?|town walls?|medieval walls?|walled town|remparts|enceinte)\b/i;
const TOWERS_RX = /\b(torri|torrioni|torricelle|torri di guardia|torri difensive|torri merlate|towers)\b/i;
const GATES_RX = /\b(porte\b|porta [A-Z]|porte urbiche|porte cittadine|porte d'accesso|porte d'ingresso|gates)\b/i;
const ROCCA_RX = /\b(rocca|cittadella|cassero|maschio|castello (?:visconteo|sforzesco|estense|malatestiano|scaligero|aragonese|angioino|svevo|normanno|di |dei |del |della )|fortezza)\b/i;

function classifyFromEvidence(
  t: TownTarget,
  wdNear: { item: WikidataWallItem; km: number }[],
  wiki: WikiTownCache | undefined,
): { walls: WallLevel; source: string; note?: string } {
  const validWd = wdNear.filter((x) => isPre1490Wikidata(x.item));
  const wdWalls = validWd.filter((x) => x.item.kinds.some((k) => k === "city_walls" || k === "city_walls_p131" || k === "fortified_town"));
  const wdGates = validWd.filter((x) => x.item.kinds.includes("city_gate"));
  const wdRocca = validWd.filter((x) =>
    x.item.kinds.some((k) => ROCCA_WD_KINDS.has(k)) ||
    /\b(rocca|cittadella|cassero|fortezza)\b/i.test(`${x.item.labelIt} ${x.item.labelEn}`),
  );

  const combinedText = [wiki?.muraExtract ?? "", wiki?.militarySection ?? "", ...(wiki?.snippets ?? [])].join("\n");
  const lines = combinedText
    .split(/(?<=[.!?])\s+|\n+/)
    .map((s) => s.trim())
    .filter((s) => s.length >= 12);

  // Explicit unwalled attestation
  const openLine = lines.find((l) => OPEN_TOWN_RX.test(l) && !CIRCUIT_TEXT_RX.test(l));
  if (openLine && wdWalls.length === 0 && wdGates.length === 0) {
    return {
      walls: 0,
      source: `${wiki?.wikiLang ?? "it"}.wikipedia (CC BY-SA 4.0), ${wiki?.wikiTitle}: open settlement attested`,
      note: openLine.slice(0, 140),
    };
  }

  // Filter sentences that attest a wall circuit valid in 1490 (skip purely post-1490 sentences)
  const circuitLines = lines.filter((l) => {
    if (!CIRCUIT_TEXT_RX.test(l) && !/^Mura di /i.test(l)) return false;
    if (POST_1490_RX.test(l) && !PRE_1490_RX.test(l)) return false;
    return true;
  });

  // Check if all attested walls were razed before 1490 without rebuilding
  const razed = circuitLines.length > 0 && circuitLines.every((l) => RAZED_PRE1490_RX.test(l) && !/\b(ricostruit|riedificat|nuov[ae] mura|ripristinat)\b/i.test(l));
  if (razed && wdWalls.length === 0 && wdGates.length === 0) {
    return {
      walls: 0,
      source: `${wiki?.wikiLang ?? "it"}.wikipedia (CC BY-SA 4.0), ${wiki?.wikiTitle}: medieval walls razed before 1490`,
      note: circuitLines[0]!.slice(0, 140),
    };
  }

  const hasWikiCircuit = Boolean(wiki?.muraTitle) || circuitLines.length > 0;
  const hasWdCircuit = wdWalls.length > 0 || wdGates.length > 0;

  if (!hasWikiCircuit && !hasWdCircuit) {
    return { walls: null, source: "none found yet" };
  }

  // Determine level 1 / 2 / 3 strictly from attested features
  const pre1490Lines = lines.filter((l) => !(POST_1490_RX.test(l) && !PRE_1490_RX.test(l)));
  const hasTowers = pre1490Lines.some((l) => TOWERS_RX.test(l));
  const hasGates = wdGates.length > 0 || pre1490Lines.some((l) => GATES_RX.test(l));
  const hasRocca =
    wdRocca.length > 0 ||
    pre1490Lines.some((l) => /\b(rocca|cittadella|cassero)\b/i.test(l) && !/\b(15\d\d|16\d\d|XVI|XVII)\b/i.test(l));

  let level: 1 | 2 | 3 = 1;
  if (hasRocca) level = 3;
  else if ((hasTowers && hasGates) || wdGates.length >= 2) level = 2;

  const srcParts: string[] = [];
  if (wiki?.muraTitle) {
    srcParts.push(`it.wikipedia (CC BY-SA 4.0), ${wiki.muraTitle}`);
  } else if (wiki?.wikiTitle && hasWikiCircuit) {
    srcParts.push(`${wiki.wikiLang ?? "it"}.wikipedia (CC BY-SA 4.0), ${wiki.wikiTitle}`);
  }
  if (wdWalls.length > 0 || wdGates.length > 0) {
    const best = (wdWalls[0] ?? wdGates[0])!.item;
    const lbl = best.labelIt || best.labelEn || best.kinds[0]!;
    const dt = best.inc !== null ? `, ${best.inc}` : "";
    srcParts.push(`Wikidata (CC0): ${lbl} (${best.qid}${dt})`);
  }

  return {
    walls: level,
    source: srcParts.join("; "),
  };
}

// --- Main ---------------------------------------------------------------------------------------------------

async function main(): Promise<void> {
  const args = new Set(process.argv.slice(2));
  const dryRun = args.has("--dry-run");
  const fetchAll = args.has("--fetch");
  const fetchWd = fetchAll || args.has("--fetch-wd") || !existsSync(WIKIDATA_CACHE);
  const fetchMissing = args.has("--fetch-missing");
  const fetchWiki = fetchAll || args.has("--fetch-wiki") || fetchMissing || !existsSync(WIKIPEDIA_CACHE);

  const hand = JSON.parse(readFileSync(HAND, "utf8")) as HandFile;
  const targets = loadTownTargets(hand);
  console.log(`Loaded ${targets.length} small towns across ${new Set(targets.map((t) => t.county)).size} counties.`);

  if (fetchWd) await fetchWikidataCache();
  if (fetchWiki) await fetchWikipediaCache(targets, fetchMissing && !fetchAll && !args.has("--fetch-wiki"));

  const wdItems = JSON.parse(readFileSync(WIKIDATA_CACHE, "utf8")) as WikidataWallItem[];
  const wikiCache = JSON.parse(readFileSync(WIKIPEDIA_CACHE, "utf8")) as Record<string, WikiTownCache>;

  // Spatial grid for Wikidata items (1-degree cells)
  const wdGrid = new Map<string, WikidataWallItem[]>();
  for (const it of wdItems) {
    const k = `${Math.floor(it.lon)},${Math.floor(it.lat)}`;
    const list = wdGrid.get(k) ?? [];
    list.push(it);
    wdGrid.set(k, list);
  }
  const nearWd = (lon: number, lat: number, maxKm = 3.5): { item: WikidataWallItem; km: number }[] => {
    const gx = Math.floor(lon);
    const gy = Math.floor(lat);
    const hits: { item: WikidataWallItem; km: number }[] = [];
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const item of wdGrid.get(`${gx + dx},${gy + dy}`) ?? []) {
          const km = haversineKm(lon, lat, item.lon, item.lat);
          if (km <= maxKm) hits.push({ item, km });
        }
      }
    }
    hits.sort((a, b) => a.km - b.km);
    return hits;
  };

  // Existing hand overrides in places-1490.json
  const handOverrides = new Map<string, HandWallEntry>();
  for (const e of hand.walls ?? []) {
    if (e.hand) handOverrides.set(townKey(e.county, e.name), e);
  }

  const entries: HandWallEntry[] = [];
  const rows: { target: TownTarget; entry: HandWallEntry }[] = [];

  for (const t of targets) {
    const k = townKey(t.county, t.keyName);
    const override = handOverrides.get(k) ?? handOverrides.get(townKey(t.county, t.name1490));
    let entry: HandWallEntry;
    if (override) {
      entry = {
        name: t.keyName,
        county: t.county,
        walls: override.walls,
        wallsSource: override.wallsSource,
        ...(override.note ? { note: override.note } : {}),
        hand: true,
      };
    } else {
      const wdNear = nearWd(t.lon, t.lat, 3.5);
      const wiki = wikiCache[k];
      const dec = classifyFromEvidence(t, wdNear, wiki);
      entry = {
        name: t.keyName,
        county: t.county,
        walls: dec.walls,
        wallsSource: dec.source,
        ...(dec.note ? { note: dec.note } : {}),
      };
    }
    entries.push(entry);
    rows.push({ target: t, entry });
  }

  if (!dryRun) {
    hand.walls = entries;
    writeFileSync(HAND, formatHandJson(hand));
    console.log(`Updated ${HAND} with ${entries.length} walls entries (${handOverrides.size} hand overrides preserved).`);
  }

  // Regional summary & full review report
  const byRegion = new Map<string, typeof rows>();
  for (const r of rows) {
    const list = byRegion.get(r.target.region) ?? [];
    list.push(r);
    byRegion.set(r.target.region, list);
  }
  const regions = [...byRegion.keys()].sort();
  const countLine = (list: typeof rows) => {
    const c = { 0: 0, 1: 0, 2: 0, 3: 0, none: 0 };
    for (const r of list) {
      if (r.entry.walls === null) c.none++;
      else c[r.entry.walls]++;
    }
    return c;
  };

  const md: string[] = [
    "# Italian Small Towns of 1490 — Walls Review",
    "",
    `Total small towns: ${rows.length}. Generated by \`scripts/places/walls.ts\` from \`data/places/places-1490.json\`, Wikidata (CC0) and Wikipedia (CC BY-SA 4.0).`,
    "",
    "Levels: `0` = open (no circuit; castle alone does not count), `1` = simple circuit, `2` = masonry circuit with towers and gates, `3` = circuit with a rocca or citadel, `none` = none found yet.",
    "",
    "## Counts by Region",
    "",
    "| Region | Total | 0 (open) | 1 (simple) | 2 (towers & gates) | 3 (rocca/citadel) | none found yet |",
    "|---|---:|---:|---:|---:|---:|---:|",
  ];
  const tot = { total: 0, 0: 0, 1: 0, 2: 0, 3: 0, none: 0 };
  for (const reg of regions) {
    const list = byRegion.get(reg)!;
    const c = countLine(list);
    tot.total += list.length;
    tot[0] += c[0];
    tot[1] += c[1];
    tot[2] += c[2];
    tot[3] += c[3];
    tot.none += c.none;
    md.push(`| ${reg} | ${list.length} | ${c[0]} | ${c[1]} | ${c[2]} | ${c[3]} | ${c.none} |`);
  }
  md.push(`| **Total** | **${tot.total}** | **${tot[0]}** | **${tot[1]}** | **${tot[2]}** | **${tot[3]}** | **${tot.none}** |`, "");

  md.push("## All 459 Towns (county, town, walls, source)", "");
  md.push("| County | Town | Walls | Source |");
  md.push("|---|---|---:|---|");
  for (const r of rows) {
    const w = r.entry.walls === null ? "none found yet" : String(r.entry.walls);
    const displayTown = r.target.name1490 === r.target.keyName ? r.target.name1490 : `${r.target.name1490} (${r.target.keyName})`;
    const src = r.entry.note ? `${r.entry.wallsSource} — ${r.entry.note}` : r.entry.wallsSource;
    md.push(`| ${r.target.county} | ${displayTown} | ${w} | ${src.replace(/\|/g, "/")} |`);
  }
  md.push("");

  mkdirSync(join(ROOT, "out"), { recursive: true });
  writeFileSync(REVIEW_OUT, md.join("\n"));
  console.log("\n" + md.slice(6, regions.length + 12).join("\n"));
  console.log(`\nWrote ${REVIEW_OUT}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
