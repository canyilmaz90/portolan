// Validate the region mapping, sea-zone seeds and generated map. Exits 1 on any error.
// Usage: npm run map:check   (after npm run map:build)

import { readFileSync } from "node:fs";
import type { Feature, MultiPolygon, Polygon } from "geojson";
import mapshaper from "mapshaper";
import { feature } from "topojson-client";
import type { GeometryCollection, GeometryObject, Topology } from "topojson-specification";
import { DETAIL_LEVELS } from "./detail.ts";
import type { MapMeta } from "./meta.ts";
import { containsPoint, polygonsOf } from "./geom.ts";
import { existsSync } from "node:fs";
import { readMapping, slug, SPLIT } from "./lib.ts";
import { ADJACENCY_OVERRIDES, ADMIN1, OUT_META, OUT_TOPO, REMOTE_ISLANDS, SEA_SEEDS, SUBREGION_SPLITS } from "./paths.ts";
import type { RemoteDecision } from "./remote.ts";
import type { Splits } from "./subregions.ts";

/** Starting provinces of 1481, held by some 300 nations or by no one. */
const REGION_COUNT = [900, 1500] as const;
const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;

const errors: string[] = [];
const warnings: string[] = [];
const readJson = <T>(path: string): T => JSON.parse(readFileSync(path, "utf8")) as T;

// --- mapping: every admin-1 exactly once, consistent names, sane ids
const mapping = readMapping();
const out = await mapshaper.applyCommands(`-i "${ADMIN1}" -filter-fields adm1_code -o format=json codes.json`);
const codes = new Set((JSON.parse(String(out["codes.json"])) as { adm1_code: string }[]).map((r) => r.adm1_code));
const seen = new Map<string, number>();
const names = new Map<string, Set<string>>();
for (const row of mapping) {
  seen.set(row.adm1_code, (seen.get(row.adm1_code) ?? 0) + 1);
  names.set(row.region_id, (names.get(row.region_id) ?? new Set()).add(`${row.region_name} (${row.continent})`));
  if (!KEBAB.test(row.region_id)) errors.push(`region id "${row.region_id}" is not kebab-case`);
}
// Regions that only seeds make up (a border of 1481 through a unit) take their names from the seeds.
const splits: Splits = existsSync(SUBREGION_SPLITS) ? readJson<Splits>(SUBREGION_SPLITS) : {};
const rowRegions = new Set(names.keys());
for (const row of mapping) {
  if (row.subregion_id !== SPLIT) continue;
  for (const seed of splits[row.adm1_code] ?? []) {
    if (!seed.region || rowRegions.has(seed.region)) continue;
    if (!KEBAB.test(seed.region)) errors.push(`region id "${seed.region}" (a seed of ${row.adm1_code}) is not kebab-case`);
    names.set(seed.region, (names.get(seed.region) ?? new Set()).add(`${seed.region_name ?? seed.region} (${row.continent})`));
  }
}
for (const code of codes) if (!seen.has(code)) errors.push(`admin-1 ${code} is not mapped to a region`);
for (const [code, n] of seen) {
  if (!codes.has(code)) errors.push(`mapping lists unknown admin-1 code ${code}`);
  if (n > 1) errors.push(`admin-1 ${code} is mapped ${n} times`);
}
for (const [id, variants] of names) {
  if (variants.size > 1) errors.push(`region ${id} has inconsistent names/continents: ${[...variants].join(" vs ")}`);
}
if (names.size < REGION_COUNT[0] || names.size > REGION_COUNT[1]) {
  errors.push(`${names.size} regions; expected ${REGION_COUNT[0]}-${REGION_COUNT[1]}`);
}

// --- generated map: every region and seed present, seeds in water, everything reachable
const meta = readJson<MapMeta>(OUT_META);
const FINEST = DETAIL_LEVELS.at(-1)!.name;
const topo = readJson<Topology>(OUT_TOPO(FINEST));
const regionShapes = (topo.objects.regions as GeometryCollection).geometries.map(
  (g: GeometryObject) => (feature(topo, g) as Feature<Polygon | MultiPolygon>).geometry,
);
const onLand = (lonLat: [number, number]) => regionShapes.some((s) => containsPoint(s, lonLat));

for (const id of names.keys()) if (!meta.regions.some((r) => r.id === id)) errors.push(`region ${id} has no geometry (clipped away?)`);
// Regions beyond the mapping are remote land given a region of its own or left unplayable (remote-islands.json).
const remoteIds = new Set(readJson<RemoteDecision[]>(REMOTE_ISLANDS).filter((d) => d.to === "own" || d.to === "unplayable").map((d) => slug(d.name)));
for (const r of meta.regions) if (!names.has(r.id) && !remoteIds.has(r.id)) errors.push(`region ${r.id} is neither in the mapping nor in remote-islands.json`);
for (const s of meta.seas) if (names.has(s.id) || remoteIds.has(s.id)) errors.push(`sea zone ${s.id} has the id of a region`);
for (const { name: detail } of DETAIL_LEVELS) {
  const t = detail === FINEST ? topo : readJson<Topology>(OUT_TOPO(detail));
  // Shape edges along the 180° cut, per side: each side must be covered pole to pole, or the renderer, which
  // joins the two sides up, shows a gap there.
  const seam: Record<"west" | "east", [number, number][]> = { west: [], east: [] };
  for (const layer of ["regions", "waters", "seas", "places", "lakes"]) {
    for (const g of (t.objects[layer] as GeometryCollection).geometries) {
      if (!g.type) {
        errors.push(`${detail} detail: ${layer} ${(g.properties as { id: string }).id} collapsed to nothing`);
        continue;
      }
      if (layer === "lakes") continue; // drawn over the land: they never reach 180°
      for (const rings of polygonsOf((feature(t, g) as Feature<Polygon | MultiPolygon>).geometry)) {
        for (const ring of rings) {
          for (let i = 1; i < ring.length; i++) {
            const [a, b] = [ring[i - 1]!, ring[i]!];
            for (const [side, lon] of [["west", -180], ["east", 180]] as const) {
              if (Math.abs(a[0]! - lon) < 1e-6 && Math.abs(b[0]! - lon) < 1e-6 && a[1] !== b[1]) seam[side].push([Math.min(a[1]!, b[1]!), Math.max(a[1]!, b[1]!)]);
            }
          }
        }
      }
    }
  }
  for (const side of ["west", "east"] as const) {
    let reached = -90;
    for (const [a, b] of seam[side].sort((p, q) => p[0] - q[0])) {
      if (a > reached + 1e-6) errors.push(`${detail} detail: nothing along the ${side} side of 180° from ${reached.toFixed(2)}° to ${a.toFixed(2)}°`);
      reached = Math.max(reached, b);
    }
    if (reached < 90 - 1e-6) errors.push(`${detail} detail: nothing along the ${side} side of 180° north of ${reached.toFixed(2)}°`);
  }
}
const seeds = readJson<{ id: string; name: string; lonLat: [number, number] }[]>(SEA_SEEDS);
const seedIds = new Set<string>();
for (const seed of seeds) {
  if (seedIds.has(seed.id)) errors.push(`duplicate sea zone id ${seed.id}`);
  seedIds.add(seed.id);
  if (!KEBAB.test(seed.id)) errors.push(`sea zone id "${seed.id}" is not kebab-case`);
  if (onLand(seed.lonLat)) errors.push(`sea zone seed ${seed.id} is on land`);
  if (!meta.seas.some((s) => s.id === seed.id)) errors.push(`sea zone ${seed.id} has too little sea (map:build says how much); remove it from the seeds file`);
}
for (const strait of readJson<{ name: string; a: [number, number]; b: [number, number] }[]>(ADJACENCY_OVERRIDES)) {
  for (const side of ["a", "b"] as const) if (!onLand(strait[side])) errors.push(`strait "${strait.name}": point ${side} is not on land`);
}

const graph = new Map<string, string[]>();
for (const r of meta.regions) graph.set(r.id, [...r.neighbors, ...r.waterNeighbors].map((n) => n.id).concat(r.seas));
for (const s of meta.seas) graph.set(s.id, [...s.neighbors.map((n) => n.id), ...s.coasts]);
const start = meta.regions[0]?.id;
const reached = new Set(start ? [start] : []);
for (const id of reached) for (const next of graph.get(id) ?? []) reached.add(next);
const unreachable = [...graph.keys()].filter((id) => !reached.has(id));
if (unreachable.length > 0) errors.push(`${unreachable.length} regions/seas unreachable from ${start}: ${unreachable.slice(0, 10).join(", ")}`);
for (const r of meta.regions) {
  if (r.neighbors.length + r.waterNeighbors.length + r.seas.length === 0) errors.push(`region ${r.id} touches nothing`);
}
for (const s of meta.seas) if (s.neighbors.length === 0) warnings.push(`sea zone ${s.id} has no neighboring sea zone`);
const regionIds = new Set(meta.regions.map((r) => r.id));
for (const lake of meta.lakes) {
  if (lake.regions.length === 0) errors.push(`lake ${lake.id} lies in no region`);
  for (const r of lake.regions) if (!regionIds.has(r)) errors.push(`lake ${lake.id} lies in unknown region ${r}`);
}
for (const r of meta.regions) if (r.areaKm2 <= 0) errors.push(`region ${r.id} has no land left once its lakes are taken out`);

// --- subregions: a region has none or covers all its units; ids kebab-case and unique; together they make the region
const subIds = new Map<string, string>();
const authored = new Set<string>();
for (const row of mapping) {
  if (!row.subregion_id) continue;
  authored.add(row.region_id);
  // A seed may put its subregion in another region: a border of 1481 through the unit.
  const subs = row.subregion_id === SPLIT ? (splits[row.adm1_code] ?? []).map((s) => ({ id: s.id, region: s.region ?? row.region_id })) : [{ id: row.subregion_id, region: row.region_id }];
  if (row.subregion_id === SPLIT && subs.length < 2) errors.push(`${row.adm1_code} is split into ${subs.length} subregion(s); split into 2 or more, or name it`);
  for (const { id, region: home } of subs) {
    authored.add(home);
    if (!KEBAB.test(id)) errors.push(`subregion id "${id}" (${row.adm1_code}) is not kebab-case`);
    const region = subIds.get(id);
    if (region !== undefined && region !== home) errors.push(`subregion ${id} is in both ${region} and ${home}`);
    subIds.set(id, home);
  }
}
for (const row of mapping) if (!row.subregion_id && authored.has(row.region_id)) errors.push(`${row.adm1_code} (${row.adm1_name}) has no subregion, but its region ${row.region_id} has`);
const subArea = new Map<string, number>();
for (const s of meta.subregions) {
  if (!regionIds.has(s.region)) errors.push(`subregion ${s.id} is in unknown region ${s.region}`);
  subArea.set(s.region, (subArea.get(s.region) ?? 0) + s.areaKm2);
}
for (const id of subIds.keys()) if (!meta.subregions.some((s) => s.id === id)) errors.push(`subregion ${id} is missing from the map`);
for (const [region, km2] of subArea) {
  const r = meta.regions.find((x) => x.id === region)!;
  if (Math.abs(km2 - r.areaKm2) > Math.max(10, r.areaKm2 * 0.01)) errors.push(`${region}'s subregions add up to ${km2} km², not its ${r.areaKm2} km²`);
}
const playableCount = meta.regions.filter((r) => r.playable).length;
if (subArea.size < playableCount) warnings.push(`${playableCount - subArea.size} of ${playableCount} playable regions have no subregions yet`);

for (const w of warnings) console.warn(`warning: ${w}`);
for (const e of errors) console.error(`error: ${e}`);
console.log(
  `${errors.length === 0 ? "ok" : "FAILED"}: ${names.size} regions from the mapping and ${meta.regions.length - names.size} from remote land, ` +
    `${meta.seas.length} sea zones, ${meta.subregions.length} subregions in ${subArea.size} regions, ${meta.lakes.length} named lakes, ${meta.landforms.length} landforms, ` +
    `${mapping.length} admin-1 units mapped; ${errors.length} errors, ${warnings.length} warnings`,
);
process.exit(errors.length === 0 ? 0 : 1);
