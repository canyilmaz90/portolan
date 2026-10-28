// Check a proposed regrouping before it's applied. The staging CSV has columns adm1_code,region_id,region_name
// (other columns are ignored) and must cover every admin-1 unit in its scope exactly once. With the columns
// subregion_id,subregion_name it checks the subregions too; a unit marked "split" takes its seed points from
// <staging>.splits.json next to the CSV (same shape as data/map/subregion-splits.json).
// A seed may carry its own region (region, region_name), where a border of 1481 runs through its unit.
// With --politics it checks who held what on 1 January 1483: an owner column (a nation id or "none" for land no state held),
// one per region (a seed whose region no row has gives its owner), and the nations defined in <staging>.nations.json (see NATION below); owners and overlords may be
// nations another area's file or data/map/staging/nations.shared.json defines.
// The scope is either a units TSV (a subset of data/raw/units.tsv, e.g. data/map/staging/<area>.scope.tsv) or
// comma-separated tokens: a country code (FRA) or a country limited to one continent file (RUS:asia).
// Usage: npm run map:groups -- data/map/staging/<area>.csv --scope data/map/staging/<area>.scope.tsv
//        npm run map:groups -- my-edit.csv --scope GBR,IRL
//        npm run map:groups -- data/map/staging/<area>.csv --scope data/map/staging/<area>.scope.tsv --politics
// Exits 1 on errors. Warnings (exclaves, tiny regions) are judgment calls to review, not failures.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { parseArgs } from "node:util";
import type { FeatureCollection, MultiPolygon, Polygon } from "geojson";
import mapshaper from "mapshaper";
import { z } from "zod";
import { readDistricts } from "./districts.ts";
import { containsPoint } from "./geom.ts";
import { parseCsv, readUnits, SPLIT, type Unit } from "./lib.ts";
import { ADMIN1, STAGING_DIR } from "./paths.ts";
import type { Splits } from "./subregions.ts";

const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;
/** A region under this gets a warning, unless it's a small nation's or a city's own. */
const TINY_KM2 = 2_000;
/** Subregions per region: a warning outside this, unless the region is small (an island, a city). */
const SUBREGIONS_PER_REGION = [2, 12] as const;
const id = z.string().regex(KEBAB, "ids are kebab-case");
const color = z.string().regex(/^#[0-9a-f]{6}$/, "colors are lowercase #rrggbb");
/** A nation's banner, as content has it (crates/content checks the nation files themselves). */
const flagSchema = z.strictObject({
  field: color,
  image: z.string().regex(/^flags\/[a-z0-9-]+\.(png|svg)$/, "an image is flags/<name>.png or .svg").optional(),
  parted: z.strictObject({ kind: z.enum(["pale", "fess", "bend", "quarterly"]), color }).optional(),
  ordinary: z.strictObject({ kind: z.enum(["cross", "saltire", "pale", "fess", "bend", "chevron", "chief", "bordure"]), color }).optional(),
  charge: z.strictObject({ icon: id, color }).optional(),
});
/** A nation of 1481 as an area's <staging>.nations.json lists it; content files are made from it later. */
const NATION = z.strictObject({
  id,
  name: z.string().min(1),
  color,
  flag: flagSchema.optional(),
  /** The county (subregion id) its capital is in. */
  capital: id,
  /** The nation it's subject to: a vassal, a tributary that was truly subject, a member of the Holy Roman Empire. */
  overlord: id.optional(),
  /** A major country a player may choose; never a subject. */
  playable: z.boolean(),
});
type Nation = z.infer<typeof NATION>;
const SMALL_REGION_KM2 = 20_000;
/** A region's largest subregion more than this many times its smallest gets a warning. */
const SUBREGION_SPREAD = 12;

const { values, positionals } = parseArgs({ allowPositionals: true, options: { scope: { type: "string" }, politics: { type: "boolean" } } });
const [file] = positionals;
if (!file || !values.scope) {
  console.error("usage: npm run map:groups -- <staging.csv> --scope <units.tsv | ISO[,ISO:continent,...]> [--politics]");
  process.exit(2);
}
const scopeCodes = values.scope.endsWith(".tsv")
  ? new Set(readFileSync(values.scope, "utf8").trimEnd().split("\n").slice(1).map((line) => line.split("\t")[0]!))
  : null;
const tokens = values.scope
  .split(",")
  .map((t) => t.trim())
  .filter(Boolean)
  .map((t) => {
    const [iso, continent] = t.split(":");
    return { iso: iso!, continent };
  });
const inScope = (u: Unit) =>
  scopeCodes ? scopeCodes.has(u.adm1_code) : tokens.some((s) => s.iso === u.iso && (!s.continent || s.continent === u.continent));

const units = readUnits();
const byCode = new Map(units.map((u) => [u.adm1_code, u]));
const errors: string[] = [];
const warnings: string[] = [];

// --- rows: known codes, in scope, once each; ids and names one-to-one
const regionOf = new Map<string, string>();
const nameOf = new Map<string, string>();
const idOfName = new Map<string, string>();
const rows = parseCsv(readFileSync(file, "utf8"));
const withSubregions = rows.length > 0 && "subregion_id" in rows[0]!;
const subOf = new Map<string, { id: string; name: string }>();
/** Each region's owners, as its rows give them (--politics). */
const ownersOf = new Map<string, Set<string>>();
for (const [i, r] of rows.entries()) {
  const line = i + 2;
  const code = (r.adm1_code ?? "").trim();
  const id = (r.region_id ?? "").trim();
  const name = (r.region_name ?? "").trim();
  const unit = byCode.get(code);
  if (!unit) {
    errors.push(`line ${line}: unknown adm1_code "${code}"`);
    continue;
  }
  if (!inScope(unit)) {
    errors.push(`line ${line}: ${code} (${unit.name}, ${unit.iso}:${unit.continent}) is outside the scope`);
    continue;
  }
  if (regionOf.has(code)) {
    errors.push(`line ${line}: ${code} (${unit.name}) is listed twice`);
    continue;
  }
  if (!KEBAB.test(id)) errors.push(`line ${line}: region_id "${id}" is not kebab-case`);
  if (!name) errors.push(`line ${line}: empty region_name`);
  const prevName = nameOf.get(id);
  if (prevName !== undefined && prevName !== name) errors.push(`line ${line}: region ${id} is named both "${prevName}" and "${name}"`);
  const prevId = idOfName.get(name);
  if (prevId !== undefined && prevId !== id) errors.push(`line ${line}: name "${name}" is used by both ${prevId} and ${id}`);
  regionOf.set(code, id);
  nameOf.set(id, name);
  idOfName.set(name, id);
  if (withSubregions) subOf.set(code, { id: (r.subregion_id ?? "").trim(), name: (r.subregion_name ?? "").trim() });
  if (values.politics) ownersOf.set(id, (ownersOf.get(id) ?? new Set()).add((r.owner ?? "").trim()));
}
/** Regions some row names; others come from seeds alone. */
const regionRows = new Set(regionOf.values());
const missing = units.filter((u) => inScope(u) && !regionOf.has(u.adm1_code));
for (const u of missing.slice(0, 40)) errors.push(`missing ${u.adm1_code} (${u.name}, ${u.iso})`);
if (missing.length > 40) errors.push(`... and ${missing.length - 40} more missing units`);

// --- regions: size and land contiguity. A separate piece is fine if it's an island (no land border at all);
// a piece that borders other land but not the rest of its own region is an exclave and gets a warning.
interface Region {
  id: string;
  name: string;
  members: Unit[];
}
const regions = new Map<string, Region>();
for (const [code, id] of regionOf) {
  const region = regions.get(id) ?? { id, name: nameOf.get(id)!, members: [] };
  region.members.push(byCode.get(code)!);
  regions.set(id, region);
}
const km2 = (us: Unit[]) => us.reduce((s, u) => s + u.km2, 0);
const label = (us: Unit[]) => {
  const top = [...us].sort((a, b) => b.km2 - a.km2).slice(0, 3).map((u) => u.name);
  return top.join(", ") + (us.length > 3 ? ` +${us.length - 3}` : "");
};
const rowsOut: string[] = [];
for (const region of [...regions.values()].sort((a, b) => km2(b.members) - km2(a.members))) {
  const members = new Set(region.members.map((u) => u.adm1_code));
  const pieces: Unit[][] = [];
  const seen = new Set<string>();
  for (const start of region.members) {
    if (seen.has(start.adm1_code)) continue;
    const piece = [start];
    seen.add(start.adm1_code);
    for (let k = 0; k < piece.length; k++) {
      for (const n of piece[k]!.neighbors) {
        if (members.has(n) && !seen.has(n)) {
          seen.add(n);
          piece.push(byCode.get(n)!);
        }
      }
    }
    pieces.push(piece);
  }
  pieces.sort((a, b) => km2(b) - km2(a));
  let islands = 0;
  for (const piece of pieces.slice(1)) {
    const codes = new Set(piece.map((u) => u.adm1_code));
    const touches = [...new Set(piece.flatMap((u) => u.neighbors).filter((n) => !codes.has(n)))];
    if (touches.length === 0) {
      islands++;
      continue;
    }
    const others = [...new Set(touches.map((n) => regionOf.get(n) ?? `${byCode.get(n)?.iso ?? "?"} (outside scope)`))];
    warnings.push(`${region.id}: exclave ${label(piece)} (${km2(piece)} km²) borders ${others.join(", ")} but not the rest of ${region.id}`);
  }
  const total = km2(region.members);
  if (total < TINY_KM2) warnings.push(`${region.id}: tiny (${total} km²); merge it into a neighbor unless it's an island or a small nation's or city's own`);
  const piecesNote = pieces.length > 1 ? `${pieces.length} pieces (${islands} island${islands === 1 ? "" : "s"})` : "";
  rowsOut.push(
    `${region.id.padEnd(28)} ${region.name.padEnd(30)} ${String(total).padStart(9)} km²  ${String(region.members.length).padStart(4)} units  ${piecesNote.padEnd(22)} ${label(region.members)}`,
  );
}

console.log(rowsOut.join("\n"));
console.log(`\n${regions.size} regions, ${km2([...regionOf.keys()].map((c) => byCode.get(c)!))} km², ${regionOf.size} units`);
const subs = withSubregions ? await checkSubregions() : new Map<string, { id: string; region: string; km2: number }>();
if (values.politics) checkPolitics(subs);
for (const w of warnings) console.log(`warning: ${w}`);
for (const e of errors) console.error(`error: ${e}`);
console.log(`${errors.length} errors, ${warnings.length} warnings`);
if (errors.length > 0) process.exit(1);

/**
 * Subregions: every unit in one (or split between seed points that lie inside it), ids kebab-case and in one region,
 * names one per id, contiguous, a sensible number per region and not wildly different in size.
 */
async function checkSubregions(): Promise<Map<string, { id: string; region: string; km2: number }>> {
  const splitsFile = file!.replace(/\.csv$/, ".splits.json");
  const splits: Splits = existsSync(splitsFile) ? (JSON.parse(readFileSync(splitsFile, "utf8")) as Splits) : {};
  const splitCodes = [...subOf].filter(([, s]) => s.id === SPLIT).map(([code]) => code);
  const shapes = new Map<string, Polygon | MultiPolygon>();
  if (splitCodes.length > 0) {
    const out = await mapshaper.applyCommands(`-i "${ADMIN1}" -filter "${JSON.stringify(splitCodes).replace(/"/g, "'")}.includes(adm1_code)" -filter-fields adm1_code -o format=geojson out.json`);
    for (const f of (JSON.parse(String(out["out.json"])) as FeatureCollection<Polygon | MultiPolygon, { adm1_code: string }>).features) shapes.set(f.properties.adm1_code, f.geometry);
  }
  interface Sub {
    id: string;
    name: string;
    region: string;
    units: Unit[];
    /** Share of a split unit's area, as an estimate. */
    km2: number;
  }
  const subs = new Map<string, Sub>();
  const add = (id: string, name: string, region: string, unit: Unit, share: number, where: string) => {
    if (!KEBAB.test(id)) errors.push(`${where}: subregion_id "${id}" is not kebab-case`);
    if (!name) errors.push(`${where}: subregion ${id} has no name`);
    const sub = subs.get(id) ?? { id, name, region, units: [], km2: 0 };
    if (sub.region !== region) errors.push(`${where}: subregion ${id} is in both ${sub.region} and ${region}`);
    if (sub.name !== name) errors.push(`${where}: subregion ${id} is named both "${sub.name}" and "${name}"`);
    if (!sub.units.includes(unit)) sub.units.push(unit);
    sub.km2 += unit.km2 * share;
    subs.set(id, sub);
  };
  for (const [code, s] of subOf) {
    const unit = byCode.get(code)!;
    const region = regionOf.get(code)!;
    if (!s.id) errors.push(`${code} (${unit.name}): no subregion_id`);
    else if (s.id !== SPLIT) add(s.id, s.name, region, unit, 1, code);
    else {
      const seeds = splits[code] ?? [];
      if (seeds.length < 2) errors.push(`${code} (${unit.name}) is split, but ${splitsFile} gives it ${seeds.length} seed(s); it needs 2 or more`);
      for (const seed of seeds) {
        // A seed may put its county in another region (a border of 1481 through the unit), with that region's
        // name and owner where no row gives them.
        const home = seed.region ?? region;
        if (seed.region !== undefined) {
          if (!KEBAB.test(seed.region)) errors.push(`${code} seed ${seed.id}: region "${seed.region}" is not kebab-case`);
          const known = nameOf.get(seed.region);
          if (seed.region_name !== undefined) {
            if (known !== undefined && known !== seed.region_name) errors.push(`${code} seed ${seed.id}: region ${seed.region} is named both "${known}" and "${seed.region_name}"`);
            nameOf.set(seed.region, seed.region_name);
          }
        }
        if (values.politics) {
          const owner = seed.owner ?? (seed.region === undefined ? undefined : regionRows.has(seed.region) ? undefined : "");
          if (owner !== undefined) ownersOf.set(home, (ownersOf.get(home) ?? new Set()).add(owner.trim()));
        }
        add(seed.id, seed.name, home, unit, 1 / seeds.length, `${code} seed ${seed.id}`);
        const shape = shapes.get(code);
        for (const at of [seed.at, ...(seed.more ?? [])]) if (shape && !containsPoint(shape, at)) errors.push(`${code} seed ${seed.id} at [${at.join(", ")}] is outside ${unit.name}`);
      }
    }
  }
  for (const key of Object.keys(splits)) if (subOf.get(key)?.id !== SPLIT) warnings.push(`${splitsFile}: ${key} isn't a unit marked split in this file`);
  for (const sub of subs.values()) if (!nameOf.has(sub.region)) errors.push(`subregion ${sub.id}: its region ${sub.region} has no name; give the seed a region_name`);
  const withCounties = new Set([...subs.values()].map((x) => x.region));
  for (const r of regionRows) if (!withCounties.has(r)) errors.push(`region ${r} has no subregion left (every seed of its units went to another region); give its rows one of their seeds' regions`);
  const named = Object.entries(splits).filter(([, seeds]) => seeds.some((s) => s.districts?.length));
  if (named.length > 0) {
    const districts = readDistricts();
    for (const [code, seeds] of named) {
      const own = new Set((districts.get(code) ?? []).map((d) => d.properties.id));
      for (const seed of seeds) for (const d of seed.districts ?? []) if (!own.has(d)) errors.push(`${code} seed ${seed.id} names district ${d}, which isn't in ${code} (npm run map:districts -- ${code})`);
    }
  }

  const byRegion = new Map<string, Sub[]>();
  for (const sub of subs.values()) byRegion.set(sub.region, [...(byRegion.get(sub.region) ?? []), sub]);
  const lines: string[] = [];
  for (const [region, list] of [...byRegion].sort((a, b) => (a[0] < b[0] ? -1 : 1))) {
    const total = list.reduce((sum, s) => sum + s.km2, 0);
    const [lo, hi] = SUBREGIONS_PER_REGION;
    if ((list.length < lo && total >= SMALL_REGION_KM2) || list.length > hi) warnings.push(`${region}: ${list.length} subregions; aim for ${lo}-${hi} (fewer only for small regions)`);
    const sizes = list.map((s) => s.km2);
    if (Math.max(...sizes) > SUBREGION_SPREAD * Math.min(...sizes)) {
      warnings.push(`${region}: subregions range from ${Math.round(Math.min(...sizes))} to ${Math.round(Math.max(...sizes))} km²; balance them unless it's deliberate`);
    }
    for (const sub of list) {
      // Contiguous over shared land borders; a split unit's seeds share its land, so they count as one piece.
      const codes = new Set(sub.units.map((u) => u.adm1_code));
      const reached = new Set([sub.units[0]!.adm1_code]);
      for (const code of reached) for (const n of byCode.get(code)!.neighbors) if (codes.has(n)) reached.add(n);
      const apart = sub.units.filter((u) => !reached.has(u.adm1_code));
      if (apart.length > 0 && apart.some((u) => u.neighbors.length > 0)) warnings.push(`${region}: subregion ${sub.id} is in pieces (${apart.map((u) => u.name).join(", ")} apart)`);
    }
    lines.push(`${region.padEnd(28)} ${String(list.length).padStart(2)} subregions  ${list.map((s) => `${s.name} (${Math.round(s.km2)})`).join(", ")}`);
  }
  console.log(`\nsubregions:\n${lines.join("\n")}\n${subs.size} subregions in ${byRegion.size} regions`);
  return subs;
}

/**
 * Who held what in 1481: one owner per region, a nation known here or in another area's file (or "none"), and this
 * file's nations well formed, with land here, a capital in their own county, a known overlord and no playable subject.
 */
function checkPolitics(subs: Map<string, { id: string; region: string; km2: number }>): void {
  const nationsFile = file!.replace(/\.csv$/, ".nations.json");
  const read = (path: string): unknown[] => {
    try {
      const data = JSON.parse(readFileSync(path, "utf8")) as unknown;
      return Array.isArray(data) ? data : [];
    } catch (e) {
      errors.push(`${path}: ${(e as Error).message}`);
      return [];
    }
  };
  const own: Nation[] = [];
  if (!existsSync(nationsFile)) errors.push(`--politics needs ${nationsFile}: the nations this area defines`);
  else
    for (const [i, raw] of read(nationsFile).entries()) {
      const parsed = NATION.safeParse(raw);
      if (parsed.success) own.push(parsed.data);
      else errors.push(`${nationsFile} [${i}]: ${parsed.error.issues.map((x) => `${x.path.join(".")}: ${x.message}`).join("; ")}`);
    }
  // Nations other areas define, and the shared list of the big ones (id and name), so a realm can span areas.
  const known = new Set(own.map((n) => n.id));
  for (const f of existsSync(STAGING_DIR) ? readdirSync(STAGING_DIR) : []) {
    const path = join(STAGING_DIR, f);
    if ((f.endsWith(".nations.json") || f === "nations.shared.json") && path !== nationsFile) {
      for (const n of read(path)) if (typeof (n as { id?: unknown }).id === "string") known.add((n as { id: string }).id);
    }
  }
  const ownerOf = new Map<string, string>();
  for (const [region, set] of ownersOf) {
    const owners = [...set];
    if (owners.length !== 1) errors.push(`${region}: ${owners.length === 0 ? "no owner" : `several owners (${owners.join(", ")})`}; a region lies inside one nation`);
    const owner = owners[0] ?? "";
    if (!owner) errors.push(`${region}: empty owner; use a nation id, or "none" for land no state held`);
    else if (owner !== "none" && !known.has(owner)) errors.push(`${region}: owner "${owner}" is in no nations file`);
    ownerOf.set(region, owner);
  }
  const icons = (createRequire(import.meta.url)("@iconify-json/game-icons/icons.json") as { icons: Record<string, unknown>; aliases?: Record<string, unknown> });
  const seen = new Set<string>();
  for (const n of own) {
    const icon = n.flag?.charge?.icon;
    if (icon && !icons.icons[icon] && !icons.aliases?.[icon]) {
      errors.push(`nation ${n.id}: no game-icons.net icon "${icon}"; search names with: grep -o '"[a-z-]*${icon.split("-")[0]}[a-z-]*":' node_modules/@iconify-json/game-icons/icons.json`);
    }
    if (seen.has(n.id)) errors.push(`${nationsFile}: nation ${n.id} is listed twice`);
    seen.add(n.id);
    const regions = [...ownerOf].filter(([, o]) => o === n.id).map(([r]) => r);
    if (regions.length === 0) errors.push(`nation ${n.id} holds no region here; define a nation in the area of its capital`);
    const capital = subs.get(n.capital);
    if (!capital) errors.push(`nation ${n.id}: capital county ${n.capital} isn't a subregion in this file`);
    else if (ownerOf.get(capital.region) !== n.id) errors.push(`nation ${n.id}: capital county ${n.capital} is in ${capital.region}, held by ${ownerOf.get(capital.region)}`);
    if (n.overlord !== undefined) {
      if (n.overlord === n.id) errors.push(`nation ${n.id} is its own overlord`);
      else if (!known.has(n.overlord)) errors.push(`nation ${n.id}: overlord "${n.overlord}" is in no nations file`);
      if (n.playable) errors.push(`nation ${n.id} is a subject, so it can't be playable`);
    }
  }
  const lines = [...new Set(ownerOf.values())].sort().map((owner) => {
    const regions = [...ownerOf].filter(([, o]) => o === owner).map(([r]) => r);
    const counties = [...subs.values()].filter((s) => regions.includes(s.region));
    const n = own.find((x) => x.id === owner);
    const km2 = Math.round(counties.reduce((sum, s) => sum + s.km2, 0));
    const tags = n ? [n.playable ? "playable" : "", n.overlord ? `subject of ${n.overlord}` : ""].filter(Boolean).join(", ") : owner === "none" ? "no state" : "defined elsewhere";
    return `${owner.padEnd(26)} ${String(regions.length).padStart(3)} regions ${String(counties.length).padStart(4)} subregions ${String(km2).padStart(8)} km²  ${tags}`;
  });
  console.log(`\nholders on 1 January 1483:\n${lines.join("\n")}\n${own.length} nations defined here`);
}
