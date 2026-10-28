// Districts: geoBoundaries' second-level units (ADM2, CC BY 4.0), the building blocks for cutting an admin-1 unit
// into counties along real lines. A split unit's districts each go whole to the nearest seed (subregions.ts), so
// county borders follow district borders (rivers, old county lines) instead of straight Voronoi edges.
// Where the composite's districts are no finer than Natural Earth's units, a country's own finer layer replaces them
// (Germany's Kreise, paths.ts). `npm run map:districts` reduces them once to data/raw/districts.json: each district
// simplified to well under the finest level's detail, with the Natural Earth unit its interior point lies in.
// `npm run map:districts -- <adm1_code,...>` lists those units' districts instead, for whoever places seeds.
// Usage: npm run map:districts
//        npm run map:districts -- UKR-322,UKR-284

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { Feature, FeatureCollection, MultiPolygon, Polygon } from "geojson";
import mapshaper from "mapshaper";
import { containsPoint } from "./geom.ts";
import { ADMIN1, DISTRICTS, DISTRICTS_FINER, DISTRICTS_SOURCE, WORLD_1483, WORLD_1492 } from "./paths.ts";

export interface DistrictProps {
  /** geoBoundaries' shapeID. */
  id: string;
  name: string;
  /** ISO 3166 alpha-3. */
  iso: string;
  /** The Natural Earth admin-1 unit its interior point lies in; empty at sea or off every unit. */
  adm1: string;
  km2: number;
  /** Interior point, [lon, lat]. */
  at: [number, number];
}

export type District = Feature<Polygon | MultiPolygon, DistrictProps>;

/** Districts by the admin-1 unit they lie in. */
export function readDistricts(): Map<string, District[]> {
  const byUnit = new Map<string, District[]>();
  if (!existsSync(DISTRICTS)) throw new Error(`${DISTRICTS} is missing; run npm run map:download && npm run map:districts`);
  for (const d of (JSON.parse(readFileSync(DISTRICTS, "utf8")) as FeatureCollection<Polygon | MultiPolygon, DistrictProps>).features) {
    if (!d.properties.adm1) continue;
    const list = byUnit.get(d.properties.adm1);
    if (list) list.push(d);
    else byUnit.set(d.properties.adm1, [d]);
  }
  return byUnit;
}

/** The state at a point on a historical map (a GeoJSON of named shapes); empty without the file or off its shapes. */
function polityAt(file: string, prop: string): (at: readonly number[]) => string {
  if (!existsSync(file)) return () => "";
  const shapes = (JSON.parse(readFileSync(file, "utf8")) as FeatureCollection<Polygon | MultiPolygon | null, Record<string, unknown>>).features.flatMap((f) => {
    const name = f.properties[prop];
    if (!f.geometry || typeof name !== "string" || !name.trim()) return [];
    const ring = (f.geometry.type === "Polygon" ? [f.geometry.coordinates] : f.geometry.coordinates).flatMap((p) => p[0]!);
    const xs = ring.map((p) => p[0]!);
    const ys = ring.map((p) => p[1]!);
    return [{ name: name.trim(), geometry: f.geometry, box: [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)] }];
  });
  return (at) => shapes.find((s) => at[0]! >= s.box[0]! && at[0]! <= s.box[2]! && at[1]! >= s.box[1]! && at[1]! <= s.box[3]! && containsPoint(s.geometry, at))?.name ?? "";
}

/** The polity at a point on historical-basemaps' 1492 map, a coarse hint. */
export const polity1492 = (): ((at: readonly number[]) => string) => polityAt(WORLD_1492, "NAME");

/** The state at a point on worldhist.org's map of 1483, the reference for who held what. */
export const polity1483 = (): ((at: readonly number[]) => string) => polityAt(WORLD_1483, "name");

function list(codes: string[]): void {
  const districts = readDistricts();
  const in1492 = polity1492();
  const in1483 = polity1483();
  for (const code of codes) {
    const own = (districts.get(code) ?? []).sort((a, b) => b.properties.at[1] - a.properties.at[1]);
    console.log(`${code}: ${own.length} districts${own.length < 2 ? " (too few: a split here is cut by distance alone)" : ""}`);
    for (const d of own) {
      const { id, name, km2, at } = d.properties;
      console.log(`  ${id}\t${name}\t${km2} km²\t[${at.join(", ")}]\t1483: ${in1483(at) || "no state"}\t1492: ${in1492(at)}`);
    }
  }
}

/** A unit's districts, where there are some to choose between (2 or more); otherwise none. */
export function districtsOf(byUnit: Map<string, District[]>, code: string): District[] {
  const own = byUnit.get(code) ?? [];
  return own.length >= 2 ? own : [];
}

async function build(): Promise<void> {
  const finer = Object.entries(DISTRICTS_FINER);
  for (const file of [DISTRICTS_SOURCE, ...finer.map(([, f]) => f)]) if (!existsSync(file)) throw new Error(`${file} is missing; run npm run map:download first`);
  const replaced = JSON.stringify(finer.map(([iso]) => iso)).replace(/"/g, "'");
  const out = await mapshaper.applyCommands(
    `-i "${DISTRICTS_SOURCE}" ${finer.map(([, f]) => `"${f}"`).join(" ")} combine-files ` +
      `-filter "!${replaced}.includes(shapeGroup)" target=geoBoundariesCGAZ_ADM2 ` +
      `-merge-layers target=* force name=districts ` +
      `-simplify interval=150 keep-shapes ` +
      `-each "id=shapeID, name=shapeName, iso=shapeGroup, km2=Math.round(this.area / 1e5) / 10" -filter-fields id,name,iso,km2 ` +
      `-points inner + name=points target=districts ` +
      `-join "${ADMIN1}" target=points fields=adm1_code ` +
      `-each "lon=Math.round(this.x * 1e4) / 1e4, lat=Math.round(this.y * 1e4) / 1e4" target=points ` +
      `-o format=json target=points points.json ` +
      `-o format=geojson precision=0.0001 target=districts districts.json`,
  );
  const points = new Map(
    (JSON.parse(String(out["points.json"])) as { id: string; adm1_code: string | null; lon: number; lat: number }[]).map((p) => [p.id, p]),
  );
  const districts = JSON.parse(String(out["districts.json"])) as FeatureCollection<Polygon | MultiPolygon | null, { id: string; name: string; iso: string; km2: number }>;
  const features: District[] = districts.features.flatMap((d) => {
    const p = points.get(d.properties.id);
    if (!d.geometry || !p) return [];
    return [{ type: "Feature", properties: { ...d.properties, name: d.properties.name.trim(), adm1: p.adm1_code ?? "", at: [p.lon, p.lat] }, geometry: d.geometry }];
  });
  writeFileSync(DISTRICTS, JSON.stringify({ type: "FeatureCollection", features }));
  const placed = features.filter((d) => d.properties.adm1).length;
  console.log(`wrote ${features.length} districts (${placed} in an admin-1 unit) to ${DISTRICTS}`);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const codes = process.argv.slice(2).flatMap((a) => a.split(",")).filter(Boolean);
  if (codes.length > 0) list(codes);
  else await build();
}
