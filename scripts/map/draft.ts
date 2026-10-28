// Auto-draft the admin-1 -> region mapping: data/map/region-map/<continent>.csv.
// This is a bootstrap so the map works now; M4 refines the CSVs into historical regions.
// Refuses to overwrite existing CSVs unless --force.
// Usage: npm run map:draft [-- --force] [-- --target 400]

import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import mapshaper from "mapshaper";
import { neighbors } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import { CONTINENTS, type Continent, haversineKm, MAPPING_COLUMNS, slug, toCsv } from "./lib.ts";
import { ADMIN0, ADMIN1, REGION_MAP_DIR } from "./paths.ts";

/** Regions grow sub-linearly with area, so Siberia and the Sahara don't swallow the region budget. */
const ALPHA = 0.6;
/** Land beyond this latitude counts at a quarter of its area: the far north was nearly empty in 1000 AD. */
const POLAR_LAT = 60;
/** Denser countries get more regions: weight x (density / world density)^BETA, a rough proxy for historical importance. */
const BETA = 0.35;
/** Land units smaller than this don't get their own region; they join a neighbor. */
const MIN_KM2 = 4000;

interface Admin1 {
  adm1_code: string;
  adm0_a3: string;
  admin: string;
  name: string;
  km2: number;
  latitude: number;
  longitude: number;
}

const { values } = parseArgs({ options: { force: { type: "boolean", default: false }, target: { type: "string", default: "400" } } });
const target = Number(values.target);
if (existsSync(REGION_MAP_DIR) && !values.force) {
  console.error(`${REGION_MAP_DIR} exists. It may contain hand edits; rerun with --force to overwrite.`);
  process.exit(1);
}

// --- load admin-1 polygons as topology (for adjacency) plus admin-0 continents
const out = await mapshaper.applyCommands(
  `-i "${ADMIN1}" -each "km2=Math.max(1, Math.round(this.area / 1e6))" ` +
    `-filter-fields adm1_code,adm0_a3,admin,name,km2,latitude,longitude -o format=topojson admin1.json ` +
    `-i "${ADMIN0}" -each "km2=this.area / 1e6" -filter-fields ADM0_A3,CONTINENT,POP_EST,km2 -o format=json admin0.json`,
);
const topo = JSON.parse(String(out["admin1.json"])) as Topology;
const layer = Object.values(topo.objects)[0] as GeometryCollection<Admin1>;
const geoms = layer.geometries;
const props = geoms.map((g) => g.properties as Admin1);
const adjacent = neighbors(geoms);
const lonLat = (i: number) => [props[i]!.longitude, props[i]!.latitude];

const admin0 = JSON.parse(String(out["admin0.json"])) as { ADM0_A3: string; CONTINENT: string; POP_EST: number; km2: number }[];
const continentOfCountry = Object.fromEntries(admin0.map((r) => [r.ADM0_A3, r.CONTINENT]));
const worldDensity = admin0.reduce((s, r) => s + r.POP_EST, 0) / admin0.reduce((s, r) => s + r.km2, 0);
const densityFactor = Object.fromEntries(
  admin0.map((r) => [r.ADM0_A3, Math.min(3, Math.max(0.3, (r.POP_EST / Math.max(1, r.km2) / worldDensity) ** BETA))]),
);
/** Natural Earth's "Seven seas (open ocean)" territories, assigned to the nearest continent. */
const OPEN_OCEAN: Record<string, Continent> = {
  ATF: "africa", SYC: "africa", SHN: "africa", MUS: "africa", HMD: "oceania",
  IOT: "asia", MDV: "asia", SGS: "south-america", CLP: "north-america",
};
function continentOf(country: string, lon: number): Continent {
  if (country === "RUS") return lon > 60 ? "asia" : "europe";
  const c = OPEN_OCEAN[country] ?? (slug(continentOfCountry[country] ?? "") as Continent);
  if (!CONTINENTS.includes(c)) throw new Error(`no continent for ${country}`);
  return c;
}

// --- units: connected pieces of one country (France and French Guiana are separate units)
const unitOf = new Array<number>(geoms.length).fill(-1);
const units: number[][] = [];
for (let start = 0; start < geoms.length; start++) {
  if (unitOf[start] !== -1) continue;
  const unit = [start];
  unitOf[start] = units.length;
  for (let k = 0; k < unit.length; k++) {
    for (const j of adjacent[unit[k]!]!) {
      if (unitOf[j] === -1 && props[j]!.adm0_a3 === props[start]!.adm0_a3) {
        unitOf[j] = units.length;
        unit.push(j);
      }
    }
  }
  units.push(unit);
}
const unitKm2 = units.map((u) => u.reduce((s, i) => s + props[i]!.km2, 0));
const effectiveKm2 = (i: number) => props[i]!.km2 * (Math.abs(props[i]!.latitude) > POLAR_LAT ? 0.25 : 1);
const unitWeight = units.map(
  (u) => u.reduce((s, i) => s + effectiveKm2(i), 0) ** ALPHA * (densityFactor[props[u[0]!]!.adm0_a3] ?? 1),
);

// --- how many regions each unit gets: k = round(scale * weight), scale fit to the target total
const big = units.map((_, u) => u).filter((u) => unitKm2[u]! >= MIN_KM2);
const regionsFor = (scale: number, u: number) =>
  Math.min(units[u]!.length, Math.max(1, Math.round(scale * unitWeight[u]!)));
let lo = 0;
let hi = 1;
for (let i = 0; i < 60; i++) {
  const mid = (lo + hi) / 2;
  if (big.reduce((s, u) => s + regionsFor(mid, u), 0) < target) lo = mid;
  else hi = mid;
}

// --- split each unit into contiguous clusters: farthest-point seeds, then balanced growth
const regionOf = new Array<number>(geoms.length).fill(-1);
const regionNodes: number[][] = [];
const weight = (i: number) => effectiveKm2(i) ** ALPHA;
for (const u of big) {
  const nodes = units[u]!;
  const k = regionsFor(hi, u);
  const seeds = [nodes.reduce((a, b) => (weight(b) > weight(a) ? b : a))];
  while (seeds.length < k) {
    const far = nodes.reduce((best, n) => {
      const d = Math.min(...seeds.map((s) => haversineKm(lonLat(n), lonLat(s))));
      return d > best.d ? { n, d } : best;
    }, { n: -1, d: -1 });
    seeds.push(far.n);
  }
  const first = regionNodes.length;
  const totals = seeds.map(() => 0);
  seeds.forEach((s, c) => {
    regionOf[s] = first + c;
    regionNodes.push([s]);
    totals[c] = weight(s);
  });
  // The lightest cluster with any unassigned neighbor takes the one closest to its seed.
  const nextPick = (): { c: number; n: number } | null => {
    for (const c of [...seeds.keys()].sort((a, b) => totals[a]! - totals[b]!)) {
      let best: { n: number; d: number } | null = null;
      for (const m of regionNodes[first + c]!) {
        for (const n of adjacent[m]!) {
          if (regionOf[n] !== -1 || unitOf[n] !== u) continue;
          const d = haversineKm(lonLat(n), lonLat(seeds[c]!));
          if (!best || d < best.d) best = { n, d };
        }
      }
      if (best) return { c, n: best.n };
    }
    return null;
  };
  let remaining = nodes.length - seeds.length;
  while (remaining > 0) {
    const pick = nextPick();
    if (!pick) throw new Error(`unit of ${props[nodes[0]!]!.admin} is not contiguous`);
    regionOf[pick.n] = first + pick.c;
    regionNodes[first + pick.c]!.push(pick.n);
    totals[pick.c]! += weight(pick.n);
    remaining--;
  }
}

// --- tiny units join a bordering region, else the nearest one within 800 km, else the nearest within
//     3000 km (remote specks like Johnston Atoll vanish at map resolution), else stand alone
const nearestRegion = (nodes: number[], maxKm: number) => {
  let best: { r: number; d: number } | null = null;
  for (let r = 0; r < regionNodes.length; r++) {
    for (const m of regionNodes[r]!) {
      for (const n of nodes) {
        const d = haversineKm(lonLat(n), lonLat(m));
        if (d <= maxKm && (!best || d < best.d)) best = { r, d };
      }
    }
  }
  return best?.r;
};
for (let u = 0; u < units.length; u++) {
  if (unitKm2[u]! >= MIN_KM2) continue;
  const nodes = units[u]!;
  const bordering = nodes.flatMap((n) => adjacent[n]!).map((n) => regionOf[n]!).find((r) => r !== -1);
  const r = bordering ?? nearestRegion(nodes, 800) ?? nearestRegion(nodes, 3000) ?? regionNodes.push([]) - 1;
  for (const n of nodes) {
    regionOf[n] = r;
    regionNodes[r]!.push(n);
  }
}

// --- name regions: "Northern Germany" style within a unit, else the largest admin-1's name
const largest = (nodes: readonly number[]) => nodes.reduce((a, b) => (props[b]!.km2 > props[a]!.km2 ? b : a));
const centroid = (nodes: readonly number[]) => {
  const km2 = nodes.reduce((s, n) => s + props[n]!.km2, 0);
  return [0, 1].map((k) => nodes.reduce((s, n) => s + lonLat(n)[k]! * props[n]!.km2, 0) / km2) as [number, number];
};
const WINDS = ["Eastern", "Northeastern", "Northern", "Northwestern", "Western", "Southwestern", "Southern", "Southeastern"];
const regionName: string[] = [];
const regionsOfUnit = new Map<number, number[]>();
regionNodes.forEach((nodes, r) => {
  const u = unitOf[nodes[0]!]!;
  regionsOfUnit.set(u, [...(regionsOfUnit.get(u) ?? []), r]);
});
const mainUnitOfCountry = new Map<string, number>();
for (const [u] of regionsOfUnit) {
  const country = props[units[u]![0]!]!.adm0_a3;
  const current = mainUnitOfCountry.get(country);
  if (current === undefined || unitKm2[u]! > unitKm2[current]!) mainUnitOfCountry.set(country, u);
}
for (const [u, regions] of regionsOfUnit) {
  const first = props[units[u]![0]!]!;
  const base = mainUnitOfCountry.get(first.adm0_a3) === u ? first.admin : props[largest(units[u]!)]!.name;
  if (regions.length === 1) {
    regionName[regions[0]!] = base;
    continue;
  }
  const [cx, cy] = centroid(units[u]!);
  const spread = Math.max(...regions.map((r) => haversineKm(centroid(regionNodes[r]!), [cx, cy])));
  const names = regions.map((r) => {
    const [x, y] = centroid(regionNodes[r]!);
    if (haversineKm([x, y], [cx, cy]) < 0.35 * spread) return `Central ${base}`;
    const angle = Math.atan2(y - cy, (x - cx) * Math.cos((cy * Math.PI) / 180));
    return `${WINDS[(Math.round(angle / (Math.PI / 4)) + 8) % 8]!} ${base}`;
  });
  const directional = regions.length <= 6 && new Set(names).size === names.length;
  regions.forEach((r, i) => (regionName[r] = directional ? names[i]! : props[largest(regionNodes[r]!)]!.name));
}

// --- write one CSV per continent
const rowsByContinent = Object.fromEntries(CONTINENTS.map((c) => [c, [] as Record<string, string>[]]));
const usedIds = new Set<string>();
for (const [r, nodes] of regionNodes.entries()) {
  const main = largest(nodes);
  const name = regionName[r]!;
  let id = slug(name) || slug(props[main]!.adm1_code);
  if (usedIds.has(id)) id = `${slug(props[main]!.admin)}-${id}`;
  for (let n = 2; usedIds.has(id); n++) id = `${id.replace(/-\d+$/, "")}-${n}`;
  usedIds.add(id);
  const meanLon = centroid(nodes)[0];
  const continent = continentOf(props[main]!.adm0_a3, meanLon);
  for (const n of nodes) {
    rowsByContinent[continent]!.push({
      adm1_code: props[n]!.adm1_code,
      adm1_name: props[n]!.name,
      country: props[n]!.admin,
      region_id: id,
      region_name: name,
    });
  }
}

mkdirSync(REGION_MAP_DIR, { recursive: true });
for (const c of CONTINENTS) {
  const rows = rowsByContinent[c]!.sort((a, b) =>
    a.region_id! < b.region_id! ? -1 : a.region_id! > b.region_id! ? 1 : a.adm1_code! < b.adm1_code! ? -1 : 1,
  );
  writeFileSync(join(REGION_MAP_DIR, `${c}.csv`), toCsv(MAPPING_COLUMNS, rows));
  console.log(`${c.padEnd(14)} ${String(new Set(rows.map((r) => r.region_id)).size).padStart(4)} regions  ${rows.length} admin-1 units`);
}
console.log(`total ${regionNodes.length} regions from ${geoms.length} admin-1 units`);
