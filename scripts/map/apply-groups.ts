// Apply staging CSVs (adm1_code,region_id,region_name, optionally subregion_id,subregion_name) to
// data/map/region-map/<continent>.csv. Check each file with map:groups first. A region's rows all move to the
// continent file holding most of its area, so a region never straddles two continents. A file without subregion
// columns leaves a unit's subregion as it was, unless the unit changes region: then it has none until redrawn.
// A staging file's seed points (<staging>.splits.json, for units marked "split") replace those units' entries in
// data/map/subregion-splits.json.
// Usage: npm run map:apply -- data/map/staging/*.csv

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parseArgs } from "node:util";
import { CONTINENTS, type Continent, MAPPING_COLUMNS, parseCsv, readMapping, readUnits, SPLIT, toCsv } from "./lib.ts";
import { REGION_MAP_DIR, SUBREGION_SPLITS } from "./paths.ts";
import type { Splits } from "./subregions.ts";

const { positionals: files } = parseArgs({ allowPositionals: true });
if (files.length === 0) {
  console.error("usage: npm run map:apply -- <staging.csv>...");
  process.exit(2);
}

const mapping = readMapping();
const km2 = new Map(readUnits().map((u) => [u.adm1_code, u.km2]));
const errors: string[] = [];

// --- collect staged rows; a unit or a region id may come from only one file
const staged = new Map<string, { id: string; name: string; sub: { id: string; name: string } | null; file: string }>();
const fileOfRegion = new Map<string, string>();
for (const file of files) {
  for (const r of parseCsv(readFileSync(file, "utf8"))) {
    const code = (r.adm1_code ?? "").trim();
    const id = (r.region_id ?? "").trim();
    const name = (r.region_name ?? "").trim();
    const sub = "subregion_id" in r ? { id: (r.subregion_id ?? "").trim(), name: (r.subregion_name ?? "").trim() } : null;
    const prev = staged.get(code);
    if (prev) errors.push(`${code} is staged in both ${basename(prev.file)} and ${basename(file)}`);
    const owner = fileOfRegion.get(id);
    if (owner && owner !== file) errors.push(`region id ${id} is used in both ${basename(owner)} and ${basename(file)}`);
    staged.set(code, { id, name, sub, file });
    fileOfRegion.set(id, file);
  }
}
const known = new Set(mapping.map((r) => r.adm1_code));
for (const code of staged.keys()) if (!known.has(code)) errors.push(`${code} is not in the region map`);
// An unstaged row keeping an old id that a staging file now uses would silently join the new region.
for (const row of mapping) {
  if (!staged.has(row.adm1_code) && fileOfRegion.has(row.region_id)) {
    errors.push(`${row.adm1_code} (${row.adm1_name}) is unstaged but its region id ${row.region_id} is reused by ${basename(fileOfRegion.get(row.region_id)!)}`);
  }
}
if (errors.length > 0) {
  for (const e of errors) console.error(`error: ${e}`);
  process.exit(1);
}

// --- apply, then give each region the continent holding most of its area
const before = new Set(mapping.map((r) => r.region_id)).size;
let changed = 0;
for (const row of mapping) {
  const s = staged.get(row.adm1_code);
  if (!s) continue;
  const sub = s.sub ?? (row.region_id === s.id ? { id: row.subregion_id, name: row.subregion_name } : { id: "", name: "" });
  if (row.region_id !== s.id || row.region_name !== s.name || row.subregion_id !== sub.id || row.subregion_name !== sub.name) {
    row.region_id = s.id;
    row.region_name = s.name;
    row.subregion_id = sub.id;
    row.subregion_name = sub.name;
    changed++;
  }
}
const areaBy = new Map<string, Map<Continent, number>>();
for (const row of mapping) {
  const byContinent = areaBy.get(row.region_id) ?? new Map<Continent, number>();
  byContinent.set(row.continent, (byContinent.get(row.continent) ?? 0) + (km2.get(row.adm1_code) ?? 0));
  areaBy.set(row.region_id, byContinent);
}
let moved = 0;
for (const row of mapping) {
  const [continent] = [...areaBy.get(row.region_id)!].sort((a, b) => b[1] - a[1])[0]!;
  if (continent !== row.continent) moved++;
  row.continent = continent;
}

const key = (r: (typeof mapping)[number]) => `${r.country}\u0000${r.region_id}\u0000${r.adm1_code}`;
for (const continent of CONTINENTS) {
  const rows = mapping.filter((r) => r.continent === continent).sort((a, b) => (key(a) < key(b) ? -1 : 1));
  writeFileSync(join(REGION_MAP_DIR, `${continent}.csv`), toCsv(MAPPING_COLUMNS, rows as unknown as Record<string, string>[]));
}

// Seed points: the staged ones replace the old; units no longer split lose theirs.
const splits: Splits = existsSync(SUBREGION_SPLITS) ? (JSON.parse(readFileSync(SUBREGION_SPLITS, "utf8")) as Splits) : {};
for (const file of files) {
  const staged = file.replace(/\.csv$/, ".splits.json");
  if (existsSync(staged)) Object.assign(splits, JSON.parse(readFileSync(staged, "utf8")) as Splits);
}
const units = new Set(mapping.map((r) => r.adm1_code));
const splitUnits = new Set(mapping.filter((r) => r.subregion_id === SPLIT).map((r) => r.adm1_code));
for (const key of Object.keys(splits)) if (units.has(key) && !splitUnits.has(key)) delete splits[key];
const sorted = Object.fromEntries(Object.entries(splits).sort(([a], [b]) => (a < b ? -1 : 1)));
writeFileSync(SUBREGION_SPLITS, JSON.stringify(sorted, null, 2) + "\n");

const after = new Set(mapping.map((r) => r.region_id)).size;
const unstaged = mapping.filter((r) => !staged.has(r.adm1_code));
console.log(`applied ${files.length} files: ${changed} rows changed, ${moved} moved continent; ${before} -> ${after} regions`);
if (unstaged.length > 0) {
  const countries = [...new Set(unstaged.map((r) => r.country))].sort();
  console.log(`${unstaged.length} rows not in any staging file kept their region (${countries.slice(0, 15).join(", ")}${countries.length > 15 ? ", ..." : ""})`);
}
