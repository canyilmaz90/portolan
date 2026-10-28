// Which islands the map draws. Natural Earth has thousands of islands, most far too small to see or to build
// on. One under MIN_ISLAND_KM2 is dropped: its area becomes sea (or the coastal waters around it) and it grows
// no coastal waters of its own. Small islands that lie close together, away from bigger land of their region
// (an atoll, a chain like the Maldives), are drawn as one island instead: the outline around them, lagoon
// and all, kept if it reaches MIN_ISLAND_KM2.

import type { Feature, FeatureCollection, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import { wrapLon } from "./projection.ts";
import { convexHull, polygonsOf, type Ring, ringArea } from "./geom.ts";
import { areaKm2, KM_PER_DEG, sampleKm } from "./sphere.ts";

/** An island smaller than this (km²) is not drawn on its own. */
export const MIN_ISLAND_KM2 = 50;
/** Islands of one region closer than this (km) form a group. */
export const GROUP_GAP_KM = 20;
/** A group's outline is its convex hull grown by this much (km), which rounds its corners. */
const ROUND_KM = 3;

type Shape = Polygon | MultiPolygon;
type Vec3 = [number, number, number];

export interface Part {
  region: string;
  rings: Ring[];
}

const RAD = Math.PI / 180;
const EARTH_KM = 6371;
const toVec = ([lon, lat]: Position): Vec3 => [
  EARTH_KM * Math.cos(lat! * RAD) * Math.cos(lon! * RAD),
  EARTH_KM * Math.cos(lat! * RAD) * Math.sin(lon! * RAD),
  EARTH_KM * Math.sin(lat! * RAD),
];

/**
 * A group number per part: parts of one region within `gapKm` of each other, directly or through other parts,
 * share it. Distances are measured in 3D between boundary samples, so groups reach across 180° and the poles.
 */
export function groupNearby(parts: Part[], gapKm: number): number[] {
  const parent = parts.map((_, i) => i);
  const find = (i: number): number => {
    while (parent[i] !== i) i = parent[i]!;
    return i;
  };
  // Samples on a grid of gapKm cells, by part: a sample's neighbors within gapKm are in its own cell or the 26
  // around it.
  const n = Math.ceil((2 * EARTH_KM) / gapKm) + 2;
  const cell = (v: number) => Math.floor((v + EARTH_KM) / gapKm);
  const key = (x: number, y: number, z: number) => (x * n + y) * n + z;
  const grid = new Map<number, Map<number, Vec3[]>>();
  const samples = parts.map((part) => sampleKm(part.rings[0]!, Math.min(gapKm / 2, 25)).map(toVec));
  samples.forEach((list, part) => {
    for (const p of list) {
      const k = key(cell(p[0]), cell(p[1]), cell(p[2]));
      const byPart = grid.get(k) ?? new Map<number, Vec3[]>();
      byPart.set(part, [...(byPart.get(part) ?? []), p]);
      grid.set(k, byPart);
    }
  });
  samples.forEach((list, i) => {
    for (const p of list) {
      const [cx, cy, cz] = [cell(p[0]), cell(p[1]), cell(p[2])];
      for (let dx = -1; dx <= 1; dx++) {
        for (let dy = -1; dy <= 1; dy++) {
          for (let dz = -1; dz <= 1; dz++) {
            for (const [j, near] of grid.get(key(cx + dx, cy + dy, cz + dz)) ?? []) {
              if (j <= i || parts[j]!.region !== parts[i]!.region || find(i) === find(j)) continue;
              if (!near.some((q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) <= gapKm)) continue;
              const [a, b] = [find(i), find(j)];
              parent[Math.max(a, b)] = Math.min(a, b);
            }
          }
        }
      }
    }
  });
  return parts.map((_, i) => find(i));
}

/**
 * The outline around each group of islands: the convex hull of their coasts, grown by ROUND_KM. Worked out in
 * km on a plane around the group (groups are small, so that's close enough). Returns lon/lat rings, which may
 * reach past 180°, and the hull's km².
 */
export function outline(groups: Ring[][]): { ring: Ring; km2: number }[] {
  return groups.map((rings) => {
    const lon0 = rings[0]![0]![0]!;
    const points = rings.flat().map(([lon, lat]) => [lon0 + wrapLon(lon! - lon0), lat!]);
    const lat0 = points.reduce((sum, p) => sum + p[1]!, 0) / points.length;
    const kx = Math.cos(lat0 * RAD) * KM_PER_DEG;
    const corners = convexHull(points.map(([lon, lat]) => [(lon! - lon0) * kx, (lat! - lat0) * KM_PER_DEG]));
    const round = Array.from({ length: 16 }, (_, k) => [ROUND_KM * Math.cos((k * Math.PI) / 8), ROUND_KM * Math.sin((k * Math.PI) / 8)]);
    const hull = convexHull(corners.flatMap(([x, y]) => round.map(([dx, dy]) => [x! + dx!, y! + dy!])));
    // The size before rounding, which would otherwise lift a lone islet over the minimum.
    return { ring: [...hull, hull[0]!].map(([x, y]) => [lon0 + x! / kx, lat0 + y! / KM_PER_DEG]), km2: ringArea(corners) };
  });
}

/** A piece of land the map draws: an island (or mainland), or the outline of a group of small islands. */
export interface LandPart extends Part {
  /** Real land: the island's area, or the total of the islands inside an outline. */
  landKm2: number;
  outline: boolean;
}

/** Which land the map draws (see the top of this file): every region's land, as parts. */
export function selectIslands(land: FeatureCollection<Shape, { id: string }>): { parts: LandPart[]; small: number; smallKm2: number } {
  const parts = land.features.flatMap((f) => polygonsOf(f.geometry).map((rings) => ({ region: f.properties.id, rings })));
  const km2 = parts.map((p) => areaKm2({ type: "Polygon", coordinates: p.rings }));
  // An exclave is not an island: a part that shares a border point with another region stays, whatever its size.
  // (Neighbors' borders have identical vertices in the source data; an exclave's coast is a hole in the land
  // around it, so holes count too.)
  const firstOwner = new Map<string, string>();
  const shared = new Set<string>();
  for (const { region, rings } of parts) {
    for (const [lon, lat] of rings.flat()) {
      const k = `${lon},${lat}`;
      const owner = firstOwner.get(k);
      if (owner === undefined) firstOwner.set(k, region);
      else if (owner !== region) shared.add(k);
    }
  }
  const touchesLand = parts.map((p) => p.rings[0]!.some(([lon, lat]) => shared.has(`${lon},${lat}`)));
  const big = (i: number) => km2[i]! >= MIN_ISLAND_KM2 || touchesLand[i]!;
  const groups = new Map<number, number[]>();
  groupNearby(parts, GROUP_GAP_KM).forEach((g, i) => groups.set(g, [...(groups.get(g) ?? []), i]));
  // A group with a big island keeps only those: the small ones are inside its coastal waters anyway. A group
  // of small islands only is drawn as its outline.
  const smallGroups = [...groups.values()].filter((members) => !members.some(big));
  const outlines = outline(smallGroups.map((members) => members.map((i) => parts[i]!.rings[0]!)));
  const smallParts = parts.map((_, i) => i).filter((i) => !big(i));
  return {
    parts: [
      ...parts.flatMap((p, i) => (big(i) ? [{ ...p, landKm2: km2[i]!, outline: false }] : [])),
      ...outlines.flatMap((o, g) => {
        const members = smallGroups[g]!;
        const landKm2 = members.reduce((sum, i) => sum + km2[i]!, 0);
        return o.km2 >= MIN_ISLAND_KM2 ? [{ region: parts[members[0]!]!.region, rings: [o.ring], landKm2, outline: true }] : [];
      }),
    ],
    small: smallParts.length,
    smallKm2: Math.round(smallParts.reduce((sum, i) => sum + km2[i]!, 0)),
  };
}

/**
 * The parts as one feature per region. An outline may take in other land (an island inside an atoll's ring, a
 * neighbor's coast): that land stays as it was. An outline reaching across 180° is cut there, with its other
 * side copied 360° over.
 */
export async function assembleLand(parts: LandPart[]): Promise<FeatureCollection<Shape, { id: string }>> {
  const byRegion = (list: Part[]): FeatureCollection<MultiPolygon, { id: string }> => {
    const polygons = new Map<string, Ring[][]>();
    for (const { region, rings } of list) polygons.set(region, [...(polygons.get(region) ?? []), rings]);
    return {
      type: "FeatureCollection",
      features: [...polygons].map(([id, coordinates]): Feature<MultiPolygon, { id: string }> => ({ type: "Feature", properties: { id }, geometry: { type: "MultiPolygon", coordinates } })),
    };
  };
  const outlines = parts.filter((p) => p.outline);
  const shifted = outlines.flatMap((b) => {
    const lons = b.rings[0]!.map((p) => p[0]!);
    const shift = Math.max(...lons) > 180 ? -360 : Math.min(...lons) < -180 ? 360 : 0;
    return shift === 0 ? [] : [{ region: b.region, rings: [b.rings[0]!.map(([lon, lat]) => [lon! + shift, lat!])] }];
  });
  const out = await mapshaper.applyCommands(
    "-i kept.json blobs.json combine-files -erase kept target=blobs -clip bbox=-180,-90,180,90 target=blobs " +
      "-merge-layers target=kept,blobs name=land -dissolve2 id target=land -o format=geojson target=land land.json",
    { "kept.json": JSON.stringify(byRegion(parts.filter((p) => !p.outline))), "blobs.json": JSON.stringify(byRegion([...outlines, ...shifted])) },
  );
  return JSON.parse(String(out["land.json"])) as FeatureCollection<Shape, { id: string }>;
}
