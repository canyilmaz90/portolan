// Subregions: the parts of a region. Never owned on their own, each has its own land, resources and towns (game
// content). A subregion is a group of its region's admin-1 units (the region-map CSVs' subregion columns), or, where
// a unit is too big to be one or a border of 1483 runs through it, a share of it: a unit marked "split" is cut between
// named seed points (data/map/subregion-splits.json), each taking the part nearest it. Where the unit has districts
// (districts.ts), each district goes whole to its nearest seed, or to the seed that names it, so the cut follows
// district borders; only land no district covers is cut by distance alone. Remote land with no units of its own
// (the Azores) is cut by distance, keyed by its region id.
// The shapes are then fitted to the land the map draws: cut to their region's final land (islands dropped, remote
// land moved away), and land no subregion covers (an atoll group's outline, remote land joining this region) goes
// to the nearest subregion of its region.

import { Delaunay } from "d3-delaunay";
import type { Feature, FeatureCollection, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import { type District, districtsOf } from "./districts.ts";
import { polygonsOf } from "./geom.ts";
import { haversineKm, type MappingRow, SPLIT, toCsv } from "./lib.ts";
import { ADMIN1 } from "./paths.ts";
import { interiorPoint } from "./places.ts";

type Shape = Polygon | MultiPolygon;

export interface SubregionSeed {
  id: string;
  name: string;
  /** [lon, lat] */
  at: [number, number];
  /** More points of the same subregion, to shape it. */
  more?: [number, number][];
  /** Districts (geoBoundaries shapeIDs) it takes whatever the distance. */
  districts?: string[];
  /**
   * The region (a starting province) it belongs to, where a border of 1481 runs through the unit; otherwise its
   * unit's row's. A region only seeds make up takes its name, and its owner (staging only), from them.
   */
  region?: string;
  region_name?: string;
  owner?: string;
}

/** Seeds by adm1_code (a unit cut into several subregions) or by region id (remote land with no units of its own). */
export type Splits = Record<string, SubregionSeed[]>;

export interface SubregionProps {
  id: string;
  region: string;
  /** Area, km², lakes included. */
  km2: number;
}

const RAD = Math.PI / 180;

/** The point inside a shape's largest polygon, for distances. */
function anchor(shape: Shape): [number, number] {
  const polygons = polygonsOf(shape);
  const size = (rings: Position[][]) => Math.abs(rings[0]!.reduce((s, p, i, r) => s + (r[(i + 1) % r.length]![0]! - p[0]!) * (r[(i + 1) % r.length]![1]! + p[1]!), 0));
  return interiorPoint(polygons.reduce((a, b) => (size(b) > size(a) ? b : a)));
}

/**
 * Each seed's share of a shape: its districts, whole, by the seed that names them or the nearest one; the rest by
 * Voronoi cells. Distances are taken in a local projection that keeps them right at the shape's latitude.
 */
export async function cutBySeeds(shape: Shape, region: string, seeds: SubregionSeed[], districts: District[] = []): Promise<Feature<Shape, { id: string; region: string }>[]> {
  const points = seeds.flatMap((s) => [s.at, ...(s.more ?? [])].map((p) => ({ id: s.id, p })));
  const lon0 = points[0]!.p[0];
  const lat0 = points.reduce((sum, { p }) => sum + p[1], 0) / points.length;
  const k = Math.cos(lat0 * RAD);
  const wrap = (lon: number) => lon0 + ((((lon - lon0 + 180) % 360) + 360) % 360) - 180;
  const local = ([lon, lat]: readonly number[]): [number, number] => [(wrap(lon!) - lon0) * k, lat!];
  const ring = polygonsOf(shape).flatMap((rings) => rings[0]!.map(local));
  const xs = [...ring.map((p) => p[0]), ...points.map(({ p }) => local(p)[0])];
  const ys = [...ring.map((p) => p[1]), ...points.map(({ p }) => local(p)[1])];
  const lo = (v: number[]) => v.reduce((a, b) => Math.min(a, b));
  const hi = (v: number[]) => v.reduce((a, b) => Math.max(a, b));
  const box = [lo(xs) - 1, lo(ys) - 1, hi(xs) + 1, hi(ys) + 1] as const;
  const voronoi = Delaunay.from(points.map(({ p }) => local(p))).voronoi([...box]);
  const cells: Feature<Polygon, { id: string }>[] = points.flatMap(({ id }, i) => {
    const cell = voronoi.cellPolygon(i) as [number, number][] | null;
    return cell ? [{ type: "Feature", properties: { id }, geometry: { type: "Polygon", coordinates: [cell.map(([x, y]) => [lon0 + x / k, y])] } }] : [];
  });
  // Cells come back in lon0's frame; copies 360° over catch a shape on the other side of 180°.
  const shifted = [-360, 0, 360].flatMap((shift) =>
    cells.map((c) => ({ ...c, geometry: { type: "Polygon" as const, coordinates: [c.geometry.coordinates[0]!.map(([lon, lat]) => [lon! + shift, lat!])] } })),
  );
  const named = new Map(seeds.flatMap((s) => (s.districts ?? []).map((d) => [d, s.id] as const)));
  const nearest = (at: [number, number]) => {
    const [x, y] = local(at);
    let [best, id] = [Infinity, points[0]!.id];
    for (const { id: seed, p } of points) {
      const [px, py] = local(p);
      const d = (px - x) ** 2 + (py - y) ** 2;
      if (d < best) [best, id] = [d, seed];
    }
    return id;
  };
  const owned = districts.map((d) => ({ ...d, properties: { id: named.get(d.properties.id) ?? nearest(d.properties.at) } }));
  const commands =
    owned.length === 0
      ? "-i cells.json shape.json combine-files -clip shape target=cells -dissolve2 id target=cells -o format=geojson target=cells out.json"
      : "-i cells.json shape.json districts.json combine-files -clip shape target=districts -clip shape target=cells -erase districts target=cells " +
        // Districts don't quite tile their unit: close the cracks between them and the cells.
        "-merge-layers target=cells,districts name=parts force -dissolve2 id gap-width=3000m target=parts -o format=geojson target=parts out.json";
  const out = await mapshaper.applyCommands(commands, {
    "cells.json": { type: "FeatureCollection", features: shifted },
    "shape.json": { type: "FeatureCollection", features: [{ type: "Feature", properties: {}, geometry: shape }] },
    "districts.json": { type: "FeatureCollection", features: owned },
  });
  const parts = (JSON.parse(String(out["out.json"])) as FeatureCollection<Shape | null, { id: string }>).features;
  const regionOf = new Map(seeds.map((s) => [s.id, s.region ?? region]));
  return parts.flatMap((f) => (f.geometry ? [{ type: "Feature" as const, properties: { id: f.properties.id, region: regionOf.get(f.properties.id) ?? region }, geometry: f.geometry }] : []));
}

export async function subregionShapes(
  mapping: MappingRow[],
  splits: Splits,
  land: FeatureCollection<Shape, { id: string }>,
  districts: Map<string, District[]> = new Map(),
): Promise<{ shapes: FeatureCollection<Shape, SubregionProps>; names: Map<string, string>; problems: string[] }> {
  const problems: string[] = [];
  const names = new Map<string, string>();
  const regionOfSub = new Map<string, string>();
  const claim = (id: string, name: string, region: string, where: string) => {
    const known = regionOfSub.get(id);
    if (known !== undefined && known !== region) problems.push(`subregion ${id} (${where}) is in both ${known} and ${region}`);
    if (names.has(id) && names.get(id) !== name) problems.push(`subregion ${id} is named both "${names.get(id)}" and "${name}"`);
    regionOfSub.set(id, region);
    names.set(id, name);
  };
  const grouped = mapping.filter((r) => r.subregion_id && r.subregion_id !== SPLIT);
  for (const r of grouped) claim(r.subregion_id, r.subregion_name, r.region_id, r.adm1_code);
  const splitRows = mapping.filter((r) => r.subregion_id === SPLIT);
  const rowRegions = new Set(mapping.map((r) => r.region_id));
  for (const r of splitRows) if (!splits[r.adm1_code]) problems.push(`${r.adm1_code} (${r.adm1_name}) is marked split but has no seeds in subregion-splits.json`);
  for (const key of Object.keys(splits)) {
    if (!splitRows.some((r) => r.adm1_code === key) && (rowRegions.has(key) || !land.features.some((f) => f.properties.id === key))) {
      problems.push(`subregion-splits.json: "${key}" is neither a unit marked split nor remote land with no units`);
    }
  }

  // Grouped units, dissolved; then each unit or remote region cut between its seeds.
  const out = await mapshaper.applyCommands(
    `-i "${ADMIN1}" -join rows.csv keys=adm1_code,adm1_code fields=subregion_id,region_id string-fields=adm1_code,subregion_id,region_id ` +
      `-filter "!!subregion_id" -dissolve2 subregion_id copy-fields=region_id -o format=geojson grouped.json`,
    { "rows.csv": toCsv(["adm1_code", "subregion_id", "region_id"], grouped as unknown as Record<string, string>[]) },
  );
  const features: Feature<Shape, { id: string; region: string }>[] = (
    JSON.parse(String(out["grouped.json"])) as FeatureCollection<Shape, { subregion_id: string; region_id: string }>
  ).features.map((f) => ({ type: "Feature", properties: { id: f.properties.subregion_id, region: f.properties.region_id }, geometry: f.geometry }));
  if (splitRows.length > 0) {
    const codes = JSON.stringify(splitRows.map((r) => r.adm1_code));
    const units = await mapshaper.applyCommands(`-i "${ADMIN1}" -filter "${codes.replace(/"/g, "'")}.includes(adm1_code)" -filter-fields adm1_code -o format=geojson units.json`);
    for (const unit of (JSON.parse(String(units["units.json"])) as FeatureCollection<Shape, { adm1_code: string }>).features) {
      const row = splitRows.find((r) => r.adm1_code === unit.properties.adm1_code)!;
      const seeds = splits[row.adm1_code] ?? [];
      for (const s of seeds) claim(s.id, s.name, s.region ?? row.region_id, row.adm1_code);
      const own = districtsOf(districts, row.adm1_code);
      for (const s of seeds) {
        for (const d of s.districts ?? []) if (!own.some((o) => o.properties.id === d)) problems.push(`subregion ${s.id} names district ${d}, which isn't in ${row.adm1_code}`);
      }
      if (seeds.length > 0) features.push(...(await cutBySeeds(unit.geometry, row.region_id, seeds, own)));
    }
  }
  for (const region of land.features) {
    const seeds = rowRegions.has(region.properties.id) ? undefined : splits[region.properties.id];
    if (!seeds) continue;
    for (const s of seeds) claim(s.id, s.name, region.properties.id, region.properties.id);
    features.push(...(await cutBySeeds(region.geometry, region.properties.id, seeds)));
  }

  // Fit to the drawn land: the land and the subregions cut into one mosaic, each piece kept by its region's own
  // subregion, or given to the nearest one.
  const mosaic = await mapshaper.applyCommands(
    "-i land.json subs.json combine-files -rename-fields target=subs sub=id,home=region " +
      "-union target=land,subs name=pieces -explode target=pieces -o format=geojson target=pieces pieces.json",
    { "land.json": land, "subs.json": { type: "FeatureCollection", features } },
  );
  const pieces = (JSON.parse(String(mosaic["pieces.json"])) as FeatureCollection<Polygon | null, { id: string | null; sub: string | null; home: string | null }>).features;
  const anchors = new Map(features.map((f) => [f.properties.id, { region: f.properties.region, at: anchor(f.geometry) }]));
  const withSubregions = new Set(features.map((f) => f.properties.region));
  const fitted: Feature<Polygon, { id: string; region: string }>[] = [];
  for (const piece of pieces) {
    const region = piece.properties.id;
    if (!piece.geometry || !region || !withSubregions.has(region)) continue;
    let sub = piece.properties.home === region ? piece.properties.sub : null;
    if (!sub) {
      const at = interiorPoint(piece.geometry.coordinates);
      let best = Infinity;
      for (const [id, a] of anchors) {
        const d = a.region === region ? haversineKm(at, a.at) : Infinity;
        if (d < best) [best, sub] = [d, id];
      }
    }
    if (sub) fitted.push({ type: "Feature", properties: { id: sub, region }, geometry: piece.geometry });
  }
  const dissolved = await mapshaper.applyCommands('-i subs.json -dissolve2 id copy-fields=region -each "km2=Math.round(this.area / 1e6)" -o format=geojson out.json', {
    "subs.json": { type: "FeatureCollection", features: fitted },
  });
  const shapes = JSON.parse(String(dissolved["out.json"])) as FeatureCollection<Shape, SubregionProps>;
  shapes.features.sort((a, b) => (a.properties.id < b.properties.id ? -1 : 1));
  for (const id of names.keys()) if (!shapes.features.some((f) => f.properties.id === id)) problems.push(`subregion ${id} has no land left on the map`);
  return { shapes, names, problems };
}
