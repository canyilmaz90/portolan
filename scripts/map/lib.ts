// Shared helpers for the map pipeline scripts (Node only; float math is fine here, it never reaches the sim).

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { REGION_MAP_DIR, UNITS } from "./paths.ts";

export const CONTINENTS = ["africa", "antarctica", "asia", "europe", "north-america", "oceania", "south-america"] as const;
export type Continent = (typeof CONTINENTS)[number];

/**
 * One row of data/map/region-map/<continent>.csv. adm1_name and country are for humans; the build ignores them.
 * subregion_id is empty until the region's subregions are drawn, and "split" for a unit cut into several by the
 * seed points in data/map/subregion-splits.json (scripts/map/subregions.ts).
 */
export interface MappingRow {
  adm1_code: string;
  adm1_name: string;
  country: string;
  region_id: string;
  region_name: string;
  subregion_id: string;
  subregion_name: string;
  continent: Continent;
}

export const MAPPING_COLUMNS = ["adm1_code", "adm1_name", "country", "region_id", "region_name", "subregion_id", "subregion_name"] as const;
/** subregion_id of a unit cut into several subregions by seed points. */
export const SPLIT = "split";

export function haversineKm([lon1, lat1]: readonly number[], [lon2, lat2]: readonly number[]): number {
  const rad = Math.PI / 180;
  const dLat = (lat2! - lat1!) * rad;
  const dLon = (lon2! - lon1!) * rad;
  const a = Math.sin(dLat / 2) ** 2 + Math.cos(lat1! * rad) * Math.cos(lat2! * rad) * Math.sin(dLon / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.min(1, Math.sqrt(a)));
}

/** Letters that don't decompose into a base letter plus accents. */
const PLAIN: Record<string, string> = { ı: "i", ø: "o", Ø: "o", æ: "ae", Æ: "ae", œ: "oe", ß: "ss", đ: "d", Đ: "d", ł: "l", Ł: "l", þ: "th", ð: "d" };

export function slug(text: string): string {
  return text
    .replace(/[ıøØæÆœßđĐłŁþð]/g, (ch) => PLAIN[ch]!)
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

export function toCsv(columns: readonly string[], rows: readonly Record<string, string>[]): string {
  const cell = (v: string) => (/[",\n]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v);
  return [columns.join(","), ...rows.map((r) => columns.map((c) => cell(r[c] ?? "")).join(","))].join("\n") + "\n";
}

export function parseCsv(text: string): Record<string, string>[] {
  const records: string[][] = [];
  let row: string[] = [];
  let cur = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    if (quoted) {
      if (ch === '"' && text[i + 1] === '"') {
        cur += '"';
        i++;
      } else if (ch === '"') quoted = false;
      else cur += ch;
    } else if (ch === '"') quoted = true;
    else if (ch === ",") {
      row.push(cur);
      cur = "";
    } else if (ch === "\n") {
      row.push(cur);
      records.push(row);
      row = [];
      cur = "";
    } else if (ch !== "\r") cur += ch;
  }
  if (cur !== "" || row.length > 0) {
    row.push(cur);
    records.push(row);
  }
  const [header, ...body] = records;
  if (!header) return [];
  return body.map((cells) => Object.fromEntries(header.map((h, i) => [h, cells[i] ?? ""])));
}

/** One row of data/raw/units.tsv (npm run map:units). */
export interface Unit {
  adm1_code: string;
  iso: string;
  country: string;
  geonunit: string;
  ne_region: string;
  type: string;
  name: string;
  name_en: string;
  km2: number;
  lon: number;
  lat: number;
  /** Continent file and region it's currently mapped to. */
  continent: string;
  region: string;
  /** adm1_codes of units sharing a land border (any country). */
  neighbors: string[];
  /** Mean and highest elevation and ruggedness (standard deviation of elevation), metres; see terrain-stats.ts. */
  elevation: number;
  peak: number;
  rugged: number;
  /** Major rivers crossing it, the greatest first. */
  rivers: string[];
  /** The polity at its label point on historical-basemaps' 1492 map: a coarse hint (districts.ts). */
  in1492: string;
  /** The state at its label point on worldhist.org's map of 1483, the reference (districts.ts). */
  in1483: string;
}

export const UNIT_COLUMNS = [
  "adm1_code", "iso", "country", "geonunit", "ne_region", "type", "name", "name_en",
  "km2", "lon", "lat", "continent", "region", "neighbors", "elevation", "peak", "rugged", "rivers", "in1492", "in1483",
] as const satisfies readonly (keyof Unit)[];

export function readUnits(): Unit[] {
  if (!existsSync(UNITS)) throw new Error(`${UNITS} is missing; run npm run map:units first`);
  const [header, ...lines] = readFileSync(UNITS, "utf8").trimEnd().split("\n");
  const cols = header!.split("\t");
  return lines.map((line) => {
    const r = Object.fromEntries(line.split("\t").map((v, i) => [cols[i], v])) as Record<string, string>;
    return {
      ...(r as unknown as Unit),
      km2: Number(r.km2),
      lon: Number(r.lon),
      lat: Number(r.lat),
      neighbors: r.neighbors ? r.neighbors.split(" ") : [],
      elevation: Number(r.elevation ?? 0),
      peak: Number(r.peak ?? 0),
      rugged: Number(r.rugged ?? 0),
      rivers: r.rivers ? r.rivers.split("; ") : [],
      in1492: r.in1492 ?? "",
      in1483: r.in1483 ?? "",
    };
  });
}

/** All mapping rows from every continent CSV. */
export function readMapping(): MappingRow[] {
  if (!existsSync(REGION_MAP_DIR)) return [];
  return readdirSync(REGION_MAP_DIR)
    .filter((f) => f.endsWith(".csv"))
    .sort()
    .flatMap((file) => {
      const continent = file.replace(/\.csv$/, "") as Continent;
      if (!CONTINENTS.includes(continent)) throw new Error(`unexpected mapping file ${file}`);
      return parseCsv(readFileSync(join(REGION_MAP_DIR, file), "utf8")).map(
        (r) => ({ subregion_id: "", subregion_name: "", ...r, continent }) as MappingRow,
      );
    });
}
