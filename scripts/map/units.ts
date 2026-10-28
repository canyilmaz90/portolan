// Write data/raw/units.tsv: one row per admin-1 unit with its country, size, label point, current region, land
// neighbors and physical facts (elevation, ruggedness, major rivers; terrain-stats.ts, from the built terrain
// tiles) and, as a coarse hint, the polity at its label point on a map of 1492 (districts.ts). It's the lookup
// table for re-cutting regions and drawing subregions, by hand or by agents;
// `npm run map:groups` checks a proposed grouping against it.
// Usage: npm run map:units

import { writeFileSync } from "node:fs";
import type { FeatureCollection, LineString, MultiLineString, MultiPolygon, Polygon } from "geojson";
import mapshaper from "mapshaper";
import { feature, neighbors } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import { polity1483, polity1492 } from "./districts.ts";
import { readMapping, UNIT_COLUMNS, type Unit } from "./lib.ts";
import { ADMIN1, RIVERS, UNITS } from "./paths.ts";
import { heightGrid, physicalStats } from "./terrain-stats.ts";
import type { RiverProps } from "./water.ts";

interface Admin1 {
  adm1_code: string;
  adm0_a3: string;
  admin: string;
  geonunit: string;
  region: string;
  type_en: string;
  name: string;
  name_en: string;
  km2: number;
  latitude: number;
  longitude: number;
}

const out = await mapshaper.applyCommands(
  `-i "${ADMIN1}" -each "km2=Math.max(1, Math.round(this.area / 1e6))" ` +
    `-filter-fields adm1_code,adm0_a3,admin,geonunit,region,type_en,name,name_en,km2,latitude,longitude -o format=topojson admin1.json`,
);
const topo = JSON.parse(String(out["admin1.json"])) as Topology;
const geoms = (Object.values(topo.objects)[0] as GeometryCollection<Admin1>).geometries;
const props = geoms.map((g) => g.properties as Admin1);
const adjacent = neighbors(geoms);
const mapped = new Map(readMapping().map((r) => [r.adm1_code, r]));
const shapes = (feature(topo, Object.values(topo.objects)[0] as GeometryCollection<Admin1>) as FeatureCollection<Polygon | MultiPolygon, Admin1>).features;
const riversOut = await mapshaper.applyCommands(
  `-i "${RIVERS}" -filter "featurecla !== 'Canal'" -each "name=name_en || name, rank=scalerank, w=strokeweig" -filter-fields name,rank,w -o format=geojson out.json`,
);
const stats = physicalStats(
  await heightGrid(),
  shapes.map((f) => f.geometry),
  props.map((p) => [p.longitude, p.latitude]),
  JSON.parse(String(riversOut["out.json"])) as FeatureCollection<LineString | MultiLineString, RiverProps>,
);

const in1492 = polity1492();
const in1483 = polity1483();
const clean = (v: string | null | undefined) => (v ?? "").replace(/\s+/g, " ").trim();
const units: Unit[] = props.map((p, i) => ({
  adm1_code: p.adm1_code,
  iso: p.adm0_a3,
  country: clean(p.admin),
  geonunit: clean(p.geonunit),
  ne_region: clean(p.region),
  type: clean(p.type_en),
  name: clean(p.name),
  name_en: clean(p.name_en),
  km2: p.km2,
  lon: Math.round(p.longitude * 100) / 100,
  lat: Math.round(p.latitude * 100) / 100,
  continent: mapped.get(p.adm1_code)?.continent ?? "",
  region: mapped.get(p.adm1_code)?.region_id ?? "",
  neighbors: [...new Set(adjacent[i]!.map((j) => props[j]!.adm1_code))].sort(),
  ...stats[i]!,
  in1492: in1492([p.longitude, p.latitude]),
  in1483: in1483([p.longitude, p.latitude]),
}));
units.sort((a, b) => (a.iso < b.iso ? -1 : a.iso > b.iso ? 1 : a.adm1_code < b.adm1_code ? -1 : 1));

const row = (u: Unit) => UNIT_COLUMNS.map((c) => (c === "neighbors" ? u.neighbors.join(" ") : c === "rivers" ? u.rivers.join("; ") : String(u[c]))).join("\t");
writeFileSync(UNITS, [UNIT_COLUMNS.join("\t"), ...units.map(row)].join("\n") + "\n");
console.log(`wrote ${units.length} units to ${UNITS}`);
