// Build the world map from Natural Earth admin-1 + our mapping, sea-zone seeds and remote-island decisions (and the
// content's seats, harbors, landmarks and holders, which stray pieces of counties may not take with them):
//   build/map/world-<level>.topo.json   lon/lat TopoJSON per detail level (detail.ts) with six objects:
//                                       "regions" (land), "seas" (open sea, by sea zone), "waters" (coastal
//                                       waters: a coastal region's sea near its coast, one piece per sea zone it
//                                       lies in; `id` is the region, `sea` the zone), "places" (named parts of
//                                       regions: Corsica in Sardinia; `id` is the region, `name` the place),
//                                       "lakes" (`id`, `km2`; drawn over the land), "rivers" (lines: `name`,
//                                       scale `rank`, stroke weight `w`; coarser levels keep fewer lakes and
//                                       rivers) and "subregions" (`id`, `region`: the parts regions are made of)
//   build/map/meta.json                 names, continents, areas, labels, adjacency, lakes, landforms
//   build/map/strays.json               the counties' stray pieces handed to their neighbors (subregions.ts), biggest first
// A sea zone is all the sea nearest its seed, coastal waters included: coastal waters say who owns the water,
// the sea zone which sea it is. The whole globe, pole to pole, cut at 180°. scripts/map/export.ts projects it for
// Godot.
// Usage: npm run map:build

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { Delaunay } from "d3-delaunay";
import type { Feature, FeatureCollection, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import { feature, neighbors } from "topojson-client";
import type { GeometryCollection, GeometryObject, Topology } from "topojson-specification";
import { DETAIL_LEVELS, type DetailName, FINEST_SCALE } from "./detail.ts";
import type { MapLake, MapMeta, MapNeighbor, MapPhysical, MapPlace, MapRegion, MapSea, MapSubregion } from "./meta.ts";
import { WORLD_WIDTH } from "./projection.ts";
import { readContentFiles } from "../content/load.ts";
import { readDistricts } from "./districts.ts";
import { containsPoint, disc, edgeSpans, polygonsOf, type Ring, spansOverlap } from "./geom.ts";
import { assembleLand, MIN_ISLAND_KM2, selectIslands } from "./islands.ts";
import { type Continent, haversineKm, type MappingRow, readMapping, SPLIT, toCsv } from "./lib.ts";
import { labelPoint } from "./label.ts";
import { landforms } from "./landforms.ts";
import { ADJACENCY_OVERRIDES, ADMIN1, GEO_REGIONS, LAKE_RULES, OUT_META, OUT_TOPO, PLACE_NAMES, REMOTE_ISLANDS, SEA_SEEDS, SUBREGION_SPLITS } from "./paths.ts";
import { type NamedArea, namePlaces } from "./places.ts";
import { MinHeap } from "./heap.ts";
import { detachRemote, type RemoteDecision } from "./remote.ts";
import { cutSubregions, type Splits, subregionShapes } from "./subregions.ts";
import { heightGrid, physicalStats } from "./terrain-stats.ts";
import { areaKm2, KM_PER_DEG, lineKm, mercatorLat, mercatorY, sampleKm, sphericalVoronoi } from "./sphere.ts";
import { inlandWaters, type LakeRules, lakesInRegions, MIN_LAKE_KM2 } from "./water.ts";

/** Coordinate grid per detail level (steps across 360°): about a third of a pixel at the level's closest zoom. */
const QUANTIZATION: Record<DetailName, number> = { lo: 10_000, mid: 40_000, hi: 100_000, max: 400_000 };
/** Per detail level, the smallest lakes (km²) and the least rivers (highest scale rank) it keeps. */
const INLAND: Record<DetailName, { lakeKm2: number; riverRank: number }> = {
  lo: { lakeKm2: 2_000, riverRank: 4 },
  mid: { lakeKm2: 500, riverRank: 6 },
  hi: { lakeKm2: 100, riverRank: 8 },
  max: { lakeKm2: MIN_LAKE_KM2, riverRank: 12 },
};
/** Coastal waters reach this far out from the coast. */
const COAST_BAND_KM = 50;
/** Spacing of the coast sample points that coastal waters are grown from: the band's outer edge dips 1 km between them. */
const COAST_STEP_KM = 20;
/** A sea zone with less sea than this is too small to keep: map:build names it. */
const MIN_ZONE_KM2 = 5_000;
/** A boundary point is on the seam when it's this close to 180° (degrees; allows for quantization). */
const SEAM_EPS = 0.05;
/** Continents drawn on the map but outside the game: no coastal waters, never owned. */
const UNPLAYABLE = new Set<string>(["antarctica"]);
const WORLD_BBOX = "bbox=-180,-90,180,90";
/** The topology's objects, as a mapshaper target. */
const LAYERS = "target=regions,waters,seas,places,lakes,rivers,subregions";

type Shape = Polygon | MultiPolygon;
interface Seed {
  id: string;
  name: string;
  lonLat: [number, number];
  /** More points of the same zone, to shape it where the nearest-seed rule alone gives a neighbor its water. */
  more?: [number, number][];
}
interface Strait {
  name: string;
  a: [number, number];
  b: [number, number];
}
/** A piece of the sea mosaic: part of a strip of coastal waters (region `id`, coast `sample`), or open sea. */
interface MosaicProps {
  id: string | null;
  sample: number | null;
  cell: string | null;
}
interface RegionInfo {
  name: string;
  continent: Continent;
  playable: boolean;
}

const readJson = <T>(path: string): T => JSON.parse(readFileSync(path, "utf8")) as T;
const collection = <G extends Shape, P>(features: Feature<G, P>[]): FeatureCollection<G, P> => ({ type: "FeatureCollection", features });
const polygonFeature = (id: string, ring: Ring): Feature<Polygon, { id: string }> => ({
  type: "Feature",
  properties: { id },
  geometry: { type: "Polygon", coordinates: [ring] },
});

// topojson-specification types properties as `{} | P`; every geometry here carries an id.
const idOf = (g: GeometryObject) => (g.properties as { id: string | null }).id;
const shapeOf = (topo: Topology, g: GeometryObject) => (feature(topo, g) as Feature<Shape>).geometry;
const arcIndices = (g: GeometryObject) =>
  ("arcs" in g ? (g.arcs as number[][] | number[][][]).flat(2) : []).map((a) => (a < 0 ? ~a : a));
/** Latitude spans where a shape's boundary runs along the 180° meridian on the west (-1) or east (1) edge. */
const seamSpans = (s: Shape, side: -1 | 1) => edgeSpans(s, (p) => (Math.abs(p[0]! - side * 180) < SEAM_EPS ? p[1]! : null));
const acrossSeam = (a: { west: [number, number][]; east: [number, number][] }, b: typeof a) =>
  spansOverlap(a.west, b.east, 0.05) || spansOverlap(a.east, b.west, 0.05);

/**
 * From the content: each county's seat, harbor and landmarks by county id (a county never loses the land they stand
 * on to a stray rule), and each province's holder by region id ("" for none).
 */
function contentFacts(): { places: Map<string, [number, number][]>; holders: Map<string, string> } {
  const places = new Map<string, [number, number][]>();
  const holders = new Map<string, string>();
  type County = { id: string; seat: [number, number]; port?: [number, number]; landmarks?: { lonLat: [number, number] }[] };
  for (const [path, file] of Object.entries(readContentFiles())) {
    if (!path.startsWith("provinces/")) continue;
    const province = file as { id: string; holder?: string | null; counties: County[] };
    holders.set(province.id, province.holder ?? "");
    for (const c of province.counties) places.set(c.id, [c.seat, ...(c.port ? [c.port] : []), ...(c.landmarks ?? []).map((l) => l.lonLat)]);
  }
  return { places, holders };
}

// ---------------------------------------------------------------- 1. mapping and coverage
const mapping = readMapping();
if (mapping.length === 0) throw new Error("no region mapping: run `npm run map:draft` first");
const coverage = await mappingProblems(mapping);
if (coverage.length > 0) throw new Error(`region mapping problems (run npm run map:check):\n${coverage.slice(0, 20).join("\n")}`);
const splits: Splits = existsSync(SUBREGION_SPLITS) ? readJson<Splits>(SUBREGION_SPLITS) : {};
const seedsOf = (row: MappingRow) => (row.subregion_id === SPLIT ? (splits[row.adm1_code] ?? []) : []);
const regionInfo = new Map<string, RegionInfo>();
/** Every row's region name: a region whose rows' units all went to other regions' seeds may still be named by them. */
const rowNames = new Map(mapping.map((r) => [r.region_id, r.region_name]));
for (const row of mapping) {
  const info = { continent: row.continent, playable: !UNPLAYABLE.has(row.continent) };
  const seeds = seedsOf(row);
  // A divided unit's row region counts only if some seed keeps it; seeds' own regions take their names.
  if (!regionInfo.has(row.region_id) && (seeds.length === 0 || seeds.some((s) => (s.region ?? row.region_id) === row.region_id))) {
    regionInfo.set(row.region_id, { name: row.region_name, ...info });
  }
  for (const s of seeds) if (s.region && !regionInfo.has(s.region)) regionInfo.set(s.region, { name: s.region_name ?? rowNames.get(s.region) ?? s.region, ...info });
}
for (const row of mapping) for (const s of seedsOf(row)) if (s.region && s.region_name && regionInfo.get(s.region)!.name !== s.region_name) regionInfo.get(s.region)!.name = s.region_name;
const playable = (id: string) => regionInfo.get(id)!.playable;
const districts = readDistricts();

// ---------------------------------------------------------------- 2. subregions, dissolved into regions
// Subregions first (subregions.ts): units grouped or cut between seeds, and their strays handed to the neighbors
// around them. A region is its subregions' land, so the two agree; a unit with no subregion goes in whole.
const facts = contentFacts();
const cut = await cutSubregions(mapping, splits, districts, facts.places, facts.holders);
if (cut.problems.length > 0) throw new Error(`subregions (run npm run map:check):\n${cut.problems.join("\n")}`);
const pieces = cut.parts.map((f): Feature<Shape, { region_id: string }> => ({ type: "Feature", properties: { region_id: f.properties.region }, geometry: f.geometry }));
const dissolved = await mapshaper.applyCommands(
  `-i "${ADMIN1}" pieces.json combine-files snap ` +
    `-join mapping.csv keys=adm1_code,adm1_code fields=region_id string-fields=adm1_code,region_id target=ne_10m_admin_1_states_provinces ` +
    `-filter-fields region_id target=ne_10m_admin_1_states_provinces -filter "!!region_id" target=ne_10m_admin_1_states_provinces ` +
    `-merge-layers target=ne_10m_admin_1_states_provinces,pieces force name=land ` +
    // Cracks between a cut unit's parts and its neighbors would become sea: close them.
    `-dissolve2 region_id gap-width=3000m target=land -each "area_km2=Math.round(this.area / 1e6)" target=land -o format=geojson target=land land.json`,
  {
    "mapping.csv": toCsv(
      ["adm1_code", "region_id"],
      mapping.map((r) => ({ adm1_code: r.adm1_code, region_id: r.subregion_id ? "" : r.region_id })),
    ),
    "pieces.json": { type: "FeatureCollection", features: pieces },
  },
);
const landRaw = JSON.parse(String(dissolved["land.json"])) as FeatureCollection<Shape, { region_id: string; area_km2: number }>;
// A region's area is its true land area, all its islands included, whichever of them the map draws.
const areaOf = new Map(landRaw.features.map((f) => [f.properties.region_id, f.properties.area_km2]));

// ---------------------------------------------------------------- 3. which land the map draws, and whose (islands.ts, remote.ts)
// Small islands are dropped or drawn as one group; land far from the rest of its region goes where
// data/map/remote-islands.json says.
const islands = selectIslands(collection(landRaw.features.map((f) => ({ type: "Feature", properties: { id: f.properties.region_id }, geometry: f.geometry }))));
const islandAreas = await namedIslands();
const remote = detachRemote(
  islands.parts,
  readJson<RemoteDecision[]>(REMOTE_ISLANDS),
  (id) => regionInfo.get(id)!.continent,
  new Set(regionInfo.keys()),
  (id) => !playable(id),
  (at) => islandAreas.filter((a) => containsPoint(a.geometry, at)).map((a) => a.name),
);
if (remote.problems.length > 0) {
  throw new Error(`remote land needs decisions in ${REMOTE_ISLANDS.replace(/.*\/data\//, "data/")}:\n${remote.problems.join("\n")}`);
}
for (const r of remote.regions) regionInfo.set(r.id, { name: r.name, continent: r.continent, playable: r.playable });
for (const { from, to, km2 } of remote.moved) {
  areaOf.set(from, areaOf.get(from)! - km2);
  areaOf.set(to, (areaOf.get(to) ?? 0) + km2);
}
const land = await assembleLand(remote.parts);

// ---------------------------------------------------------------- 4. named parts of regions (places.ts)
const places = namePlaces(
  land.features.map((f) => ({ id: f.properties.id, name: regionInfo.get(f.properties.id)!.name, geometry: f.geometry })),
  islandAreas,
);

// ---------------------------------------------------------------- 5. lakes and rivers (water.ts)
// Drawn over the land, as they were around 1000 AD; region areas leave the lakes' water out.
const inland = await inlandWaters(land, readJson<LakeRules>(LAKE_RULES));
const lakeWater = await lakesInRegions(land, inland.lakes);

// ---------------------------------------------------------------- 6. subregions (subregions.ts, terrain-stats.ts)
// Fitted to the land drawn, with their physical facts from the terrain tiles' heights, the rivers and the lakes.
const subregions = await subregionShapes(cut, mapping, splits, land);
if (subregions.problems.length > 0) throw new Error(`subregions (run npm run map:check):\n${subregions.problems.join("\n")}`);
const subLakeWater = await lakesInRegions(subregions.shapes, inland.lakes);
const lakeNames = new Map(inland.lakes.features.filter((f) => f.properties.name).map((f) => [f.properties.id, f.properties.name]));
const lakesOfSub = new Map<string, string[]>();
for (const [lake, subs] of subLakeWater.regions) for (const sub of subs) if (lakeNames.has(lake)) lakesOfSub.set(sub, [...(lakesOfSub.get(sub) ?? []), lakeNames.get(lake)!]);
const subPhysical = new Map<string, MapPhysical>();
if (subregions.shapes.features.length > 0) {
  const stats = physicalStats(
    await heightGrid(),
    subregions.shapes.features.map((f) => f.geometry),
    subregions.shapes.features.map((f) => labelPoint(f.geometry)),
    inland.rivers,
  );
  subregions.shapes.features.forEach((f, i) => subPhysical.set(f.properties.id, { ...stats[i]!, lakes: lakesOfSub.get(f.properties.id) ?? [] }));
}

// ---------------------------------------------------------------- 7. coastal waters: sea within COAST_BAND_KM of each region's coast
// Sample the coastline (arcs used by exactly one region). Each sample's strip of coastal waters is its Voronoi
// cell, cut to the band's reach: a circle of radius COAST_BAND_KM around every sample. Step 8 cuts all the cells
// to the reach in one go, so neighbors share exact edges: cutting each cell to its own circle left hairline
// slits of open sea between the pieces. This runs in Mercator, where a true circle stays a circle (its radius
// scaled by 1/cos(lat)) and Voronoi cells keep their local shape. Samples near the seam get a copy 360° over,
// so water at 180° can belong to a coast just across it.
const landTopo = JSON.parse(
  String((await mapshaper.applyCommands("-i land.json -o format=topojson no-quantization out.json", { "land.json": land }))["out.json"]),
) as Topology;
const arcUses = new Map<number, string[]>();
for (const g of (Object.values(landTopo.objects)[0] as GeometryCollection).geometries) {
  for (const a of arcIndices(g)) arcUses.set(a, [...(arcUses.get(a) ?? []), idOf(g)!]);
}
const coastXY: [number, number][] = [];
const coastRadius: number[] = [];
const coastOwner: string[] = [];
// A cut along the seam is not a coast: arcs are split where they run along 180° (the unquantized cut is exact).
const onSeam = (p: Position) => Math.abs(Math.abs(p[0]!) - 180) < 1e-9;
const offSeam = (arc: Position[]) =>
  arc.reduce<Position[][]>((runs, p, i) => {
    if (i > 0 && onSeam(p) && onSeam(arc[i - 1]!)) runs.push([p]);
    else runs.at(-1)!.push(p);
    return runs;
  }, [[]]);
for (const [arc, owners] of arcUses) {
  if (owners.length !== 1 || !playable(owners[0]!)) continue;
  for (const [lon, lat] of offSeam(landTopo.arcs[arc]!).flatMap((run) => (run.length > 1 ? sampleKm(run, COAST_STEP_KM) : []))) {
    const radius = COAST_BAND_KM / KM_PER_DEG / Math.cos((lat! * Math.PI) / 180);
    for (const shift of Math.abs(lon!) > 150 ? [0, -360 * Math.sign(lon!)] : [0]) {
      coastXY.push([lon! + shift, mercatorY(lat!)]);
      coastRadius.push(radius);
      coastOwner.push(owners[0]!);
    }
  }
}
const min = (v: number[]) => v.reduce((a, b) => Math.min(a, b));
const max = (v: number[]) => v.reduce((a, b) => Math.max(a, b));
const [xs, ys, pad] = [coastXY.map(([x]) => x), coastXY.map(([, y]) => y), max(coastRadius)];
const coastCells = Delaunay.from(coastXY).voronoi([min(xs) - pad, min(ys) - pad, max(xs) + pad, max(ys) + pad]);
const fromMercator = ([x, y]: Position): Position => [x!, mercatorLat(y!)];
const territories: Feature<Polygon, { id: string; sample: number }>[] = [];
const reach: Feature<Polygon, { id: string }>[] = [];
coastXY.forEach((p, i) => {
  const cell = coastCells.cellPolygon(i) as Ring | null; // null for duplicate points
  if (!cell) return;
  territories.push({ type: "Feature", properties: { id: coastOwner[i]!, sample: i }, geometry: { type: "Polygon", coordinates: [cell.map(fromMercator)] } });
  reach.push(polygonFeature("reach", disc(p, coastRadius[i]!, 32).map(fromMercator)));
});

// ---------------------------------------------------------------- 8. sea zones and coastal waters
// A zone's sea starts as what lies nearest its seed on the globe (a spherical Voronoi cell), so zones behave the
// same at the poles and across 180° as anywhere else. But a cell knows nothing of land: the Java Sea's reached
// across Java into the Indian Ocean through its straits. So zones are settled on the open sea, where coastal
// waters close the straits off, and each strip of coastal waters goes to the zone of the open sea it faces
// (settleZones). Cells come back unwrapped; copies 360° over fill in what they cross the seam with. Erase first,
// clip to the map last, and erase with land that touches the seam copied 360° over: when an erase edge lies on
// 180°, where the clip cuts, mapshaper leaves zero-width slivers along it that simplification then opens into gaps.
const seeds = readJson<Seed[]>(SEA_SEEDS);
const seedPoints = seeds.flatMap((s) => [s.lonLat, ...(s.more ?? [])].map((lonLat) => ({ id: s.id, lonLat })));
const cells = sphericalVoronoi(seedPoints.map((p) => p.lonLat)).flatMap((ring, i) =>
  [-360, 0, 360].map((shift) => polygonFeature(seedPoints[i]!.id, ring.map(([lon, lat]) => [lon! + shift, lat!]))),
);
const seamCopies = land.features.flatMap((f) =>
  polygonsOf(f.geometry).flatMap((rings) => {
    const lons = rings[0]!.map((p) => p[0]!);
    const shifts = [...(lons.some((l) => l > 180 - SEAM_EPS) ? [-360] : []), ...(lons.some((l) => l < -180 + SEAM_EPS) ? [360] : [])];
    return shifts.map((shift): Feature<Polygon, { id: string }> => ({
      type: "Feature",
      properties: f.properties,
      geometry: { type: "Polygon", coordinates: rings.map((r) => r.map(([lon, lat]) => [lon! + shift, lat!])) },
    }));
  }),
);
const wrappedLand = collection<Shape, { id: string }>([...land.features, ...seamCopies]);
// The strips and the sea, cut into one mosaic (so neighbors share exact edges): a piece with a sample is part of
// that sample's strip of coastal waters, a piece without is open sea; every piece has the cell it lies in. The
// land is erased as one pre-dissolved mask: erasing with many separate shapes loses holes that only their union
// forms (the open Gulf of Mexico disappeared that way once).
const mosaicOut = await mapshaper.applyCommands(
  "-i land.json strips.json reach.json cells.json combine-files -dissolve2 target=land -dissolve2 target=reach " +
    `-clip reach target=strips -erase land target=strips -clip ${WORLD_BBOX} target=strips ` +
    `-dissolve2 target=cells id -erase land target=cells -clip ${WORLD_BBOX} target=cells -rename-fields target=cells cell=id ` +
    "-union target=strips,cells name=mosaic -explode target=mosaic -o format=topojson no-quantization target=mosaic mosaic.json",
  { "land.json": wrappedLand, "strips.json": collection(territories), "reach.json": collection(reach), "cells.json": collection(cells) },
);
const mosaic = JSON.parse(String(mosaicOut["mosaic.json"])) as Topology;
const mosaicPieces = (mosaic.objects.mosaic as GeometryCollection<MosaicProps>).geometries;
const settled = settleZones(mosaic, mosaicPieces, seeds, (i) => [coastXY[i]![0], mercatorLat(coastXY[i]![1])]);
const pieceFeatures = <P>(keep: (props: MosaicProps, zone: string) => P | null) =>
  collection(
    mosaicPieces.flatMap((g, i) => {
      const zone = settled.zone[i] ?? null;
      const props = zone === null ? null : keep(g.properties as MosaicProps, zone);
      return props === null ? [] : [{ type: "Feature" as const, properties: props, geometry: shapeOf(mosaic, g) }];
    }),
  );
const partsOut = await mapshaper.applyCommands(
  "-i regions.json waters.json seas.json places.json lakes.json rivers.json subregions.json zones.json combine-files -dissolve2 target=waters id,sea " +
    `-dissolve2 target=seas id -dissolve2 target=zones sea -o format=topojson no-quantization ${LAYERS} parts.json ` +
    "-o format=geojson target=zones zones.json",
  {
    "regions.json": land,
    "waters.json": pieceFeatures((p, zone) => (p.sample === null ? null : { id: p.id!, sea: zone })),
    "seas.json": pieceFeatures((p, zone) => (p.sample === null ? { id: zone } : null)),
    "places.json": collection(places.map((p): Feature<MultiPolygon, { id: string; name: string }> => ({ type: "Feature", properties: { id: p.region, name: p.name }, geometry: { type: "MultiPolygon", coordinates: p.polygons } }))),
    "lakes.json": inland.lakes,
    "rivers.json": inland.rivers,
    "subregions.json": collection(subregions.shapes.features.map((f) => ({ ...f, properties: { id: f.properties.id, region: f.properties.region } }))),
    "zones.json": pieceFeatures((_, zone) => ({ sea: zone })),
  },
);
const parts = String(partsOut["parts.json"]);
const zoneShapes = (JSON.parse(String(partsOut["zones.json"])) as FeatureCollection<Shape, { sea: string }>).features;

// ---------------------------------------------------------------- 9. simplify and write each detail level
// Simplify in the cylindrical equal-area projection, then store lon/lat again. Equal-area, so detail is spread by
// true area as on screen; cylindrical, so the seam and the poles stay straight lines: in Equal Earth the 180°
// meridian curves, and a simplified seam edge became a chord that cut into the shapes beside it.
// Finest level first, each simplified from the one before: simplifying the raw parts straight to the coarsest
// level collapsed some large shapes to nothing.
const RAD = Math.PI / 180;
const toEqualArea = ([lon, lat]: Position): Position => [lon!, Math.sin(lat! * RAD) / RAD];
const toLonLat = ([x, y]: Position): Position => [x!, Math.asin(Math.max(-1, Math.min(1, y! * RAD))) / RAD];
const mapArcs = (text: string, f: (p: Position) => Position): string => {
  const topo = JSON.parse(text) as Topology;
  topo.arcs = topo.arcs.map((arc) => arc.map(f));
  return JSON.stringify(topo);
};
/** Simplification resolution (degrees at the equator) for a level: a pixel where the next level takes over. */
const intervalFor = (level: number) => 1 / ((DETAIL_LEVELS[level + 1]?.from ?? FINEST_SCALE) * (WORLD_WIDTH / 360));
/**
 * Hand-kept lakes (data/map/lakes.json's `historic`) and the ones it lists in `smooth` (a coarse Natural Earth outline)
 * keep their unsimplified outline at the finest level, rounded by Chaikin's corner cutting, so their shores are soft
 * where simplification would leave a ruled polygon (and cut a small lake to a kite). `before` is the topology before
 * that level's simplification, `simplified` after it; every ring of these lakes is one arc of its own.
 */
function softenLakes(simplified: string, before: string): string {
  const rules = JSON.parse(readFileSync(LAKE_RULES, "utf8")) as LakeRules & { smooth?: string[] };
  const names = new Set([...rules.historic.map((l) => l.name), ...(rules.smooth ?? [])]);
  const from = JSON.parse(before) as Topology;
  const to = JSON.parse(simplified) as Topology;
  const lakes = (t: Topology) => (t.objects.lakes as GeometryCollection<{ id: string; name: string }>).geometries as { type: string; arcs: any; properties: { id: string; name: string } }[];
  const ringOf = (arcs: number[]): Position[] => {
    const ring: Position[] = [];
    for (const i of arcs) {
      const arc = i >= 0 ? from.arcs[i]! : [...from.arcs[~i]!].reverse();
      ring.push(...(ring.length ? arc.slice(1) : arc));
    }
    return ring;
  };
  const chaikin = (ring: Position[]): Position[] => {
    const open = ring.slice(0, -1);
    const out: Position[] = [];
    open.forEach((a, k) => {
      const b = open[(k + 1) % open.length]!;
      out.push([0.75 * a[0]! + 0.25 * b[0]!, 0.75 * a[1]! + 0.25 * b[1]!], [0.25 * a[0]! + 0.75 * b[0]!, 0.25 * a[1]! + 0.75 * b[1]!]);
    });
    return [...out, out[0]!];
  };
  const original = new Map(lakes(from).map((g) => [g.properties.id, g]));
  for (const g of lakes(to)) {
    const src = original.get(g.properties.id);
    if (!src || !names.has(g.properties.name) || (src.type !== "Polygon" && src.type !== "MultiPolygon")) continue;
    const polygons: number[][][] = src.type === "Polygon" ? [src.arcs] : src.arcs;
    const rebuilt = polygons.map((rings) =>
      rings.map((arcs) => {
        let ring = ringOf(arcs);
        for (let n = 0; n < 3; n++) ring = chaikin(ring);
        to.arcs.push(ring);
        return [to.arcs.length - 1];
      }),
    );
    g.type = src.type;
    g.arcs = src.type === "Polygon" ? rebuilt[0]! : rebuilt;
  }
  return JSON.stringify(to);
}
const final: Partial<Record<DetailName, Topology>> = {};
// Pass text, not objects: mapshaper modifies input objects in place, which corrupted the finest level for step 10.
let source = mapArcs(parts, toEqualArea);
for (let level = DETAIL_LEVELS.length - 1; level >= 0; level--) {
  const detail = DETAIL_LEVELS[level]!.name;
  const { lakeKm2, riverRank } = INLAND[detail];
  const before = source;
  const simplified = await mapshaper.applyCommands(
    `-i in.json -filter target=lakes "km2 >= ${lakeKm2} || (${lakeKm2 === MIN_LAKE_KM2} && typeof authored != 'undefined' && authored)" -filter target=rivers "rank <= ${riverRank}" ` +
      `-simplify planar interval=${intervalFor(level)} keep-shapes -o format=topojson no-quantization ${LAYERS} out.json`,
    { "in.json": source },
  );
  source = String(simplified["out.json"]);
  if (level === DETAIL_LEVELS.length - 1) source = softenLakes(source, before);
  const out = await mapshaper.applyCommands(`-i in.json -o format=topojson quantization=${QUANTIZATION[detail]} ${LAYERS} out.json`, {
    "in.json": mapArcs(source, toLonLat),
  });
  const text = String(out["out.json"]);
  final[detail] = JSON.parse(text) as Topology;
  const path = OUT_TOPO(detail);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
  console.log(`wrote ${path.replace(/.*\/build\//, "build/")} (${(text.length / 1e6).toFixed(2)} MB, ${final[detail].arcs.flat().length} points)`);
}

// ---------------------------------------------------------------- 10. metadata: labels, adjacency, distances, subregions, lakes, landforms
const meta = buildMeta(final[DETAIL_LEVELS.at(-1)!.name]!, zoneShapes, await landforms());
mkdirSync(dirname(OUT_META), { recursive: true });
writeFileSync(OUT_META, JSON.stringify(meta, null, 1) + "\n");
const own = remote.regions.filter((r) => r.playable).length;
console.log(
  `wrote build/map/meta.json: ${meta.regions.length} regions (${meta.regions.filter((r) => r.coastal).length} coastal; ` +
    `${own} of them remote land of its own, ${remote.regions.length - own} remote land left unplayable), ${meta.seas.length} sea zones, ` +
    `${meta.places.length} named places, ${meta.subregions.length} subregions in ${new Set(meta.subregions.map((s) => s.region)).size} regions, ` +
    `${inland.lakes.features.length} lakes (${meta.lakes.length} named), ` +
    `${inland.rivers.features.length} river lines, ${meta.landforms.length} landforms; ${islands.small} islands under ${MIN_ISLAND_KM2} km² (${islands.smallKm2} km² in all) ` +
    `dropped or drawn in groups; ${coastXY.length} coast samples; ${settled.joined} pieces of open sea cut off from their seed joined ` +
    `a neighboring zone, ${settled.lakes} lakes left out; ${subregions.strays.length} stray pieces of subregions ` +
    `(${subregions.strays.reduce((sum, s) => sum + s.km2, 0)} km²) joined the one around them (build/map/strays.json)`,
);
writeFileSync(`${dirname(OUT_META)}/strays.json`, JSON.stringify(subregions.strays.toSorted((a, b) => b.km2 - a.km2).map(({ geometry: _, ...s }) => s), null, 1) + "\n");
if (settled.small.length > 0) {
  console.log(`sea zones with too little sea, under ${MIN_ZONE_KM2} km² (remove them from ${SEA_SEEDS.replace(/.*\/data\//, "data/")}): ${settled.small.join(", ")}`);
}

// ================================================================= helpers

async function mappingProblems(rows: MappingRow[]): Promise<string[]> {
  const out = await mapshaper.applyCommands(`-i "${ADMIN1}" -filter-fields adm1_code -o format=json codes.json`);
  const codes = new Set((JSON.parse(String(out["codes.json"])) as { adm1_code: string }[]).map((r) => r.adm1_code));
  const seen = new Map<string, number>();
  for (const r of rows) seen.set(r.adm1_code, (seen.get(r.adm1_code) ?? 0) + 1);
  return [
    ...[...codes].filter((c) => !seen.has(c)).map((c) => `admin-1 ${c} is not mapped to any region`),
    ...[...seen].filter(([c]) => !codes.has(c)).map(([c]) => `mapping lists unknown admin-1 code ${c}`),
    ...[...seen].filter(([, n]) => n > 1).map(([c, n]) => `admin-1 ${c} is mapped ${n} times`),
  ];
}

/**
 * Natural Earth's islands and island groups, by English name, with data/map/place-names.json applied (renames,
 * keyed by the source's local or English name, and names to leave out). Continent-sized groups (scale rank 0-1:
 * the Malay Archipelago, the West Indies, Polynesia...) are too general to name anything by.
 */
async function namedIslands(): Promise<NamedArea[]> {
  const out = await mapshaper.applyCommands(
    `-i "${GEO_REGIONS}" -filter "FEATURECLA === 'Island' || (FEATURECLA === 'Island group' && SCALERANK > 1)" ` +
      "-filter-fields NAME_EN,NAME -o format=geojson out.json",
  );
  const fc = JSON.parse(String(out["out.json"])) as FeatureCollection<Shape, { NAME_EN: string | null; NAME: string }>;
  const { rename, ignore } = readJson<{ rename: Record<string, string>; ignore: string[] }>(PLACE_NAMES);
  return fc.features
    .map((f) => ({ name: rename[f.properties.NAME] ?? rename[f.properties.NAME_EN ?? ""] ?? f.properties.NAME_EN ?? f.properties.NAME, geometry: f.geometry }))
    .filter((a) => !ignore.includes(a.name));
}

/**
 * Which zone each piece of the mosaic belongs to (null: left out).
 * 1. A zone's home is the open sea holding its seed, or failing that (a seed in coastal waters) the nearest open
 *    sea of its cell within two band widths, plus open sea of its cell linked to that across the seam.
 * 2. Other open sea joins the zone it shares the longest border with, through open sea only: coastal waters
 *    close off straits, so sea behind an island chain goes to the zone on its own side.
 * 3. Open sea left over is enclosed by coastal waters: it keeps its cell's zone. Enclosed by land alone, it's a
 *    lake and left out.
 * 4. Each strip of coastal waters goes to the zone it reaches first through the strips, by distance between
 *    their coast samples: a strip beside open sea starts out in the zone of the open sea it borders most, and
 *    one holding a seed in that seed's zone. So a strip on a concave coast, cut off from the open sea by its
 *    neighbors, goes with them, and a sea that's all coastal waters (Marmara) goes to its own seed rather than
 *    to the open sea beyond its straits. A strip that reaches no zone at all keeps its cell's.
 */
function settleZones(
  topo: Topology,
  pieces: GeometryObject[],
  seeds: Seed[],
  sampleAt: (sample: number) => [number, number],
): { zone: (string | null)[]; joined: number; lakes: number; small: string[] } {
  const props = pieces.map((g) => g.properties as MosaicProps);
  const isStrip = props.map((p) => p.sample !== null);
  // The mosaic also has what its layers enclose, land included: pieces in no cell aren't sea.
  const isOpen = props.map((p) => p.sample === null && p.cell !== null);
  const shapes = pieces.map((g) => shapeOf(topo, g));
  const nb = neighbors(pieces);
  const seam = shapes.map((s) => ({ west: seamSpans(s, -1), east: seamSpans(s, 1) }));
  // seam links count as borders too (no shared arcs there)
  const onSeamPieces = shapes.map((_, i) => i).filter((i) => seam[i]!.west.length + seam[i]!.east.length > 0);
  const links = shapes.map((_, i) => [...nb[i]!, ...(onSeamPieces.includes(i) ? onSeamPieces.filter((k) => k !== i && acrossSeam(seam[i]!, seam[k]!)) : [])]);
  const arcLength = topo.arcs.map(lineKm);
  const arcs = pieces.map((g) => new Set(arcIndices(g)));
  const shared = (a: number, b: number) => [...arcs[a]!].filter((x) => arcs[b]!.has(x)).reduce((s, x) => s + arcLength[x]!, 0) || 1e-9;
  const zone: (string | null)[] = pieces.map(() => null);

  const openByCell = new Map<string, number[]>();
  props.forEach((p, i) => {
    if (isOpen[i]) openByCell.set(p.cell!, [...(openByCell.get(p.cell!) ?? []), i]);
  });
  for (const seed of seeds) {
    const ids = openByCell.get(seed.id) ?? [];
    const distance = (i: number) => Math.min(...polygonsOf(shapes[i]!).flatMap((rings) => rings[0]!.map((p) => haversineKm(seed.lonLat, p))));
    const home =
      ids.find((i) => containsPoint(shapes[i]!, seed.lonLat)) ??
      ids.filter((i) => distance(i) <= 2 * COAST_BAND_KM).sort((a, b) => distance(a) - distance(b))[0];
    if (home === undefined) continue;
    const zoneParts = [home];
    for (let k = 0; k < zoneParts.length; k++) {
      for (const i of ids) if (!zoneParts.includes(i) && acrossSeam(seam[zoneParts[k]!]!, seam[i]!)) zoneParts.push(i);
    }
    for (const i of zoneParts) zone[i] = seed.id;
  }
  let joined = 0;
  for (let changed = true; changed; ) {
    changed = false;
    pieces.forEach((_, i) => {
      if (!isOpen[i] || zone[i] !== null) return;
      let best: { zone: string; len: number } | null = null;
      for (const k of links[i]!) {
        if (!isOpen[k] || zone[k] === null) continue;
        const len = shared(i, k);
        if (!best || len > best.len) best = { zone: zone[k]!, len };
      }
      if (best) {
        zone[i] = best.zone;
        if (best.zone !== props[i]!.cell) joined++;
        changed = true;
      }
    });
  }
  let lakes = 0;
  pieces.forEach((_, i) => {
    if (!isOpen[i] || zone[i] !== null) return;
    if (links[i]!.some((k) => isStrip[k])) zone[i] = props[i]!.cell;
    else lakes++;
  });
  const strips = new Map<number, number[]>();
  props.forEach((p, i) => {
    if (p.sample !== null) strips.set(p.sample, [...(strips.get(p.sample) ?? []), i]);
  });
  // Dijkstra over the strips from every source at once; each strip keeps the zone of the source it's nearest.
  const best = new Map<number, { km: number; zone: string }>();
  const queue = new MinHeap<{ km: number; sample: number; zone: string }>((a, b) => a.km - b.km);
  for (const [sample, members] of strips) {
    const facing = new Map<string, number>();
    for (const i of members) {
      for (const k of links[i]!) if (isOpen[k] && zone[k] !== null) facing.set(zone[k]!, (facing.get(zone[k]!) ?? 0) + shared(i, k));
    }
    const top = [...facing].sort((a, b) => b[1] - a[1])[0];
    if (top) queue.push({ km: 0, sample, zone: top[0] });
  }
  for (const seed of seeds) {
    const holder = [...strips].find(([, members]) => members.some((i) => containsPoint(shapes[i]!, seed.lonLat)));
    if (holder) queue.push({ km: 0, sample: holder[0], zone: seed.id });
  }
  for (let next = queue.pop(); next; next = queue.pop()) {
    if (best.has(next.sample)) continue;
    best.set(next.sample, { km: next.km, zone: next.zone });
    const here = sampleAt(next.sample);
    for (const i of strips.get(next.sample)!) {
      for (const k of links[i]!) {
        const other = props[k]!.sample;
        if (other === null || best.has(other)) continue;
        queue.push({ km: next.km + Math.max(1, haversineKm(here, sampleAt(other))), sample: other, zone: next.zone });
      }
    }
  }
  for (const [sample, members] of strips) {
    const area = members.map((i) => areaKm2(shapes[i]!));
    const fallback = props[members[area.indexOf(Math.max(...area))]!]!.cell;
    for (const i of members) zone[i] = best.get(sample)?.zone ?? fallback;
  }
  const zoneKm2 = new Map<string, number>();
  pieces.forEach((_, i) => {
    if (zone[i] !== null) zoneKm2.set(zone[i]!, (zoneKm2.get(zone[i]!) ?? 0) + areaKm2(shapes[i]!));
  });
  const small = seeds.filter((s) => (zoneKm2.get(s.id) ?? 0) < MIN_ZONE_KM2).map((s) => `${s.id} (${Math.round(zoneKm2.get(s.id) ?? 0)} km²)`);
  return { zone, joined, lakes, small };
}

function buildMeta(topo: Topology, zoneShapes: Feature<Shape, { sea: string }>[], landformList: MapMeta["landforms"]): MapMeta {
  type Kind = "land" | "water" | "sea";
  const layers: [Kind, GeometryCollection][] = [
    ["land", topo.objects.regions as GeometryCollection],
    ["water", topo.objects.waters as GeometryCollection],
    ["sea", topo.objects.seas as GeometryCollection],
  ];
  const all = layers.flatMap(([, obj]) => obj.geometries);
  const kind = layers.flatMap(([k, obj]) => obj.geometries.map(() => k));
  // Land and coastal waters carry their region's id; open sea its zone's. Coastal waters also carry their zone.
  const ids = all.map((g) => idOf(g)!);
  const zoneOf = all.map((g, i) => (kind[i] === "water" ? (g.properties as { sea: string | null }).sea : kind[i] === "sea" ? ids[i]! : null));
  const shapes = all.map((g) => shapeOf(topo, g));

  const adjacency = neighbors(all).map((list) => new Set(list));
  const seam = shapes.map((s) => ({ west: seamSpans(s, -1), east: seamSpans(s, 1) }));
  for (let a = 0; a < all.length; a++) {
    for (let b = a + 1; b < all.length; b++) {
      if (acrossSeam(seam[a]!, seam[b]!)) {
        adjacency[a]!.add(b);
        adjacency[b]!.add(a);
      }
    }
  }

  const regionLabel = new Map<string, [number, number]>();
  all.forEach((_, i) => {
    if (kind[i] === "land") regionLabel.set(ids[i]!, labelPoint(shapes[i]!));
  });
  const seaLabel = new Map(zoneShapes.map((f) => [f.properties.sea, labelPoint(f.geometry)]));
  const km = (a: [number, number], b: [number, number]) => Math.round(haversineKm(a, b));

  const landNeighbors = new Map<string, MapNeighbor[]>();
  const waterNeighbors = new Map<string, MapNeighbor[]>();
  const regionSeas = new Map<string, Set<string>>();
  const seaCoasts = new Map<string, Set<string>>();
  const seaNeighbors = new Map<string, MapNeighbor[]>();
  const link = (map: Map<string, MapNeighbor[]>, a: string, b: string, km: number, strait?: string) => {
    const list = map.get(a) ?? [];
    if (!list.some((n) => n.id === b)) list.push({ id: b, km, ...(strait ? { strait } : {}) });
    map.set(a, list);
  };
  const addTo = (map: Map<string, Set<string>>, a: string, b: string) => map.set(a, (map.get(a) ?? new Set()).add(b));
  const inSea = (region: string, zone: string | null) => {
    if (zone === null) return; // coastal waters on a lake
    addTo(regionSeas, region, zone);
    addTo(seaCoasts, zone, region);
  };

  // A region's coastal waters are in their zones; its coast is on the zones it touches.
  all.forEach((_, i) => {
    if (kind[i] === "water") inSea(ids[i]!, zoneOf[i]!);
  });
  for (let a = 0; a < all.length; a++) {
    for (const b of adjacency[a]!) {
      const [ka, kb, ia, ib, za, zb] = [kind[a]!, kind[b]!, ids[a]!, ids[b]!, zoneOf[a]!, zoneOf[b]!];
      if (ka !== "land" && kb !== "land" && za !== null && zb !== null && za !== zb) {
        link(seaNeighbors, za, zb, km(seaLabel.get(za)!, seaLabel.get(zb)!));
      }
      if (ka === "land" && kb !== "land") inSea(ia, zb);
      if (ka === "sea" || kb === "sea" || ia === ib) continue; // below: between regions, by land or coastal waters
      if (ka === "land" && kb === "land") link(landNeighbors, ia, ib, km(regionLabel.get(ia)!, regionLabel.get(ib)!));
      else link(waterNeighbors, ia, ib, km(regionLabel.get(ia)!, regionLabel.get(ib)!));
    }
  }
  for (const strait of readJson<Strait[]>(ADJACENCY_OVERRIDES)) {
    const find = (lonLat: [number, number]) => all.findIndex((_, i) => kind[i] === "land" && containsPoint(shapes[i]!, lonLat));
    const [a, b] = [find(strait.a), find(strait.b)];
    if (a < 0 || b < 0) {
      console.warn(`warning: strait "${strait.name}": ${a < 0 ? "a" : "b"} is not on land`);
      continue;
    }
    if (ids[a] !== ids[b]) {
      const d = km(regionLabel.get(ids[a]!)!, regionLabel.get(ids[b]!)!);
      link(landNeighbors, ids[a]!, ids[b]!, d, strait.name);
      link(landNeighbors, ids[b]!, ids[a]!, d, strait.name);
    }
  }

  const seaName = new Map(seeds.map((s) => [s.id, s.name]));
  const coastal = new Set(ids.filter((_, i) => kind[i] === "water"));
  const byId = <T extends { id: string }>(list: T[] = []) => list.sort((x, y) => (x.id < y.id ? -1 : 1));
  const sorted = (set?: Set<string>) => [...(set ?? [])].sort();
  const regions: MapRegion[] = [...regionLabel.keys()].map((id) => {
    const info = regionInfo.get(id)!;
    return {
      id,
      name: info.name,
      continent: info.continent,
      playable: info.playable,
      areaKm2: (areaOf.get(id) ?? 0) - (lakeWater.km2.get(id) ?? 0),
      label: regionLabel.get(id)!,
      neighbors: byId(landNeighbors.get(id)),
      coastal: coastal.has(id),
      waterNeighbors: byId(waterNeighbors.get(id)),
      seas: sorted(regionSeas.get(id)),
    };
  });
  const seas: MapSea[] = [...seaLabel.keys()].map((id) => ({
    id,
    name: seaName.get(id)!,
    label: seaLabel.get(id)!,
    neighbors: byId(seaNeighbors.get(id)),
    coasts: sorted(seaCoasts.get(id)),
  }));
  const placeList: MapPlace[] = (topo.objects.places as GeometryCollection).geometries
    .map((g) => {
      const { id, name } = g.properties as { id: string; name: string };
      return { region: id, name, label: labelPoint(shapeOf(topo, g)) };
    })
    .sort((x, y) => (x.region === y.region ? (x.name < y.name ? -1 : 1) : x.region < y.region ? -1 : 1));
  const lakes: MapLake[] = (topo.objects.lakes as GeometryCollection).geometries.flatMap((g) => {
    const { id, km2 } = g.properties as { id: string; km2: number };
    const lake = inland.lakes.features.find((f) => f.properties.id === id)!;
    if (!lake.properties.name) return [];
    return [{ id, name: lake.properties.name, label: labelPoint(shapeOf(topo, g)), areaKm2: km2, regions: lakeWater.regions.get(id) ?? [] }];
  });
  return { format: 6, regions: byId(regions), subregions: subregionMeta(topo, regions), seas: byId(seas), places: placeList, lakes: byId(lakes), landforms: landformList };
}

/** Subregions: label, area without lakes, coast, neighbors (across 180° too) and physical facts. */
/**
 * Subregions' meta. Their areas are their shapes', scaled so a region's add up to its own (from its units): the
 * shapes of an island region are the land as drawn, where small islands are dropped or drawn as their group's
 * outline (the Maldives' atolls).
 */
function subregionMeta(topo: Topology, regions: readonly MapRegion[]): MapSubregion[] {
  const subs = (topo.objects.subregions as GeometryCollection).geometries;
  const water = [...(topo.objects.waters as GeometryCollection).geometries, ...(topo.objects.seas as GeometryCollection).geometries];
  const all = [...subs, ...water];
  const adjacency = neighbors(all).map((list) => new Set(list));
  const seam = subs.map((g) => {
    const shape = shapeOf(topo, g);
    return { west: seamSpans(shape, -1), east: seamSpans(shape, 1) };
  });
  for (let a = 0; a < subs.length; a++) {
    for (let b = a + 1; b < subs.length; b++) {
      if (acrossSeam(seam[a]!, seam[b]!)) {
        adjacency[a]!.add(b);
        adjacency[b]!.add(a);
      }
    }
  }
  const drawn = new Map(subregions.shapes.features.map((f) => [f.properties.id, f.properties.km2]));
  const shapeKm2 = (id: string) => (drawn.get(id) ?? 0) - (subLakeWater.km2.get(id) ?? 0);
  const regionShapes = new Map<string, number>();
  for (const f of subregions.shapes.features) regionShapes.set(f.properties.region, (regionShapes.get(f.properties.region) ?? 0) + shapeKm2(f.properties.id));
  const regionArea = new Map(regions.map((r) => [r.id, r.areaKm2]));
  const areaOf = (id: string, region: string) => Math.round((shapeKm2(id) * (regionArea.get(region) ?? 0)) / (regionShapes.get(region) || 1));
  return subs
    .map((g, i): MapSubregion => {
      const { id, region } = g.properties as { id: string; region: string };
      const near = [...adjacency[i]!];
      return {
        id,
        name: subregions.names.get(id)!,
        region,
        areaKm2: areaOf(id, region),
        label: labelPoint(shapeOf(topo, g)),
        coastal: near.some((j) => j >= subs.length),
        neighbors: [...new Set(near.filter((j) => j < subs.length && j !== i).map((j) => idOf(subs[j]!)!))].sort(),
        physical: subPhysical.get(id)!,
      };
    })
    .sort((x, y) => (x.id < y.id ? -1 : 1));
}
