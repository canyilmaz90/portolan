// The downloaded sources (data/raw/places/, from npm run places:download: data/places/sources.json), read as plain
// data: GeoNames' populated places and Buringh's town sizes. Both are untrusted text, parsed field by field.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../map/paths.ts";

export const RAW = join(ROOT, "data/raw/places");

export interface Gazetted {
  id: number;
  name: string;
  lon: number;
  lat: number;
  /** GeoNames' feature code: PPL, PPLA3 (in Italy, a comune's seat) and the like. */
  code: string;
  country: string;
  /** Today's people, 0 when GeoNames has none. */
  pop: number;
  /** Its other names (GeoNames' alternate names, in no order): "Milano" for GeoNames' "Milan". */
  other: string[];
}

/** GeoNames' codes kept: places people live in. Left out: sections of a place (PPLX), and abandoned, destroyed or
 * merely historical sites (PPLQ, PPLW, PPLH). */
const KEPT = new Set(["PPL", "PPLA", "PPLA2", "PPLA3", "PPLA4", "PPLC", "PPLCH", "PPLL", "PPLF", "PPLR", "PPLS", "PPLG"]);

/** Codes that mark a commune's seat (or higher) in each country's dump: Italy's comuni are ADM3, France's communes
 * ADM4, Switzerland's Gemeinden ADM3, Slovenia's občine ADM1, Croatia's općine ADM2, San Marino's castelli ADM1. */
const SEAT_CODES: Record<string, string[]> = {
  IT: ["PPLA3", "PPLA2", "PPLA", "PPLC"],
  FR: ["PPLA4", "PPLA3", "PPLA2", "PPLA", "PPLC"],
  CH: ["PPLA3", "PPLA2", "PPLA", "PPLC"],
  SI: ["PPLA", "PPLC"],
  HR: ["PPLA2", "PPLA", "PPLC"],
  SM: ["PPLA", "PPLC"],
};
/** Whether a place is a commune's seat. Outside Italy the dumps mark few communes by code, but give people only to
 * communes and the larger places, so a place of 300 people or more counts there too. */
export const isCommuneSeat = (g: Pick<Gazetted, "code" | "country" | "pop">): boolean =>
  (SEAT_CODES[g.country]?.includes(g.code) ?? false) || (g.country !== "IT" && g.pop >= 300);

export const GEONAMES = ["IT", "FR", "CH", "SI", "HR", "SM"];

/** The populated places of the dumps within lon/lat bounds [west, south, east, north]. */
export function readGeoNames(bounds: [number, number, number, number], countries = GEONAMES, dir = RAW): Gazetted[] {
  const [w, s, e, n] = bounds;
  const out: Gazetted[] = [];
  for (const cc of countries) {
    const file = join(dir, `geonames-${cc}`, `${cc}.txt`);
    if (!existsSync(file)) throw new Error(`${file} is missing: run npm run places:download`);
    for (const line of readFileSync(file, "utf8").split("\n")) {
      const f = line.split("\t");
      if (f.length < 15 || f[6] !== "P" || !KEPT.has(f[7]!)) continue;
      const lat = Number(f[4]);
      const lon = Number(f[5]);
      if (!(lon >= w && lon <= e && lat >= s && lat <= n)) continue;
      const pop = Number(f[14]);
      // Alternate names, without the codes and the scripts other than Latin that GeoNames files among them.
      const other = f[3]!.split(",").map((x) => x.trim()).filter((x) => x && /^[\p{Script=Latin}\s'’.-]+$/u.test(x) && x !== f[1]);
      out.push({ id: Number(f[0]), name: f[1]!.trim(), lon, lat, code: f[7]!, country: f[8]!, pop: Number.isFinite(pop) && pop > 0 ? pop : 0, other });
    }
  }
  return out.sort((a, b) => a.id - b.id);
}

export interface Urban {
  name: string;
  /** Other names Buringh gives. */
  other: string[];
  lon: number;
  lat: number;
  /** People in 1500 (Buringh's thousands, times a thousand); 0 under a thousand. */
  pop1500: number;
  pop1400: number;
  /** How the 1500 figure was found: "proxied", "imputed", "interpolated" or a source's. */
  nature: string;
}

const unquote = (s: string): string => s.replace(/^"|"$/g, "").trim();
const decimal = (s: string): number => Number(unquote(s).replace(",", "."));

/** Buringh's European urban population (DANS 2021): one row per town and year. */
export function readBuringh(bounds: [number, number, number, number], file = join(RAW, "buringh-eup.tab")): Urban[] {
  if (!existsSync(file)) throw new Error(`${file} is missing: run npm run places:download`);
  const [w, s, e, n] = bounds;
  const lines = readFileSync(file, "utf8").split("\n");
  const head = lines[0]!.split("\t").map(unquote);
  const col = (name: string) => {
    const i = head.indexOf(name);
    if (i < 0) throw new Error(`Buringh's table has no column ${name}`);
    return i;
  };
  const [cCity, cOther, cLat, cLon, cYear, cPop, cNature] = [
    col("city"), col("synonymsandhistoricalnames"), col("latitudeindegrees"), col("longitudeindegrees"), col("year"),
    col("inhabitantsin000-s"), col("natureofestimate"),
  ];
  const towns = new Map<string, Urban>();
  for (const line of lines.slice(1)) {
    const f = line.split("\t");
    if (f.length < head.length) continue;
    const lat = decimal(f[cLat]!);
    const lon = decimal(f[cLon]!);
    if (!(lon >= w && lon <= e && lat >= s && lat <= n)) continue;
    const name = unquote(f[cCity]!);
    const key = `${name}|${lon}|${lat}`;
    let t = towns.get(key);
    if (!t) {
      const other = unquote(f[cOther]!).split(",").map((x) => x.trim()).filter(Boolean);
      t = { name, other, lon, lat, pop1500: 0, pop1400: 0, nature: "" };
      towns.set(key, t);
    }
    const year = decimal(f[cYear]!);
    const pop = decimal(f[cPop]!) * 1000;
    if (year === 1500) {
      t.pop1500 = Number.isFinite(pop) ? Math.round(pop) : 0;
      t.nature = unquote(f[cNature]!);
    } else if (year === 1400) t.pop1400 = Number.isFinite(pop) ? Math.round(pop) : 0;
  }
  return [...towns.values()].sort((a, b) => a.name.localeCompare(b.name) || a.lon - b.lon);
}
