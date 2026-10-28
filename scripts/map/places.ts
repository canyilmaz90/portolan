// Real names for land that lies apart from a region's main land: Corsica in Sardinia, the Aleutian Islands in
// Alaska. Names come from Natural Earth's islands and island groups. A region's parts are named by the most
// general such feature that leaves out its main land (the Aleutian Islands, not each island), unless a more
// specific one takes in the same parts (Bali, not the Lesser Sunda Islands); a name that's already part of the
// region's name (Labrador in Newfoundland and Labrador) is left out.

import type { MultiPolygon, Polygon } from "geojson";
import polylabel from "polylabel";
import { containsPoint, polygonsOf, type Ring } from "./geom.ts";
import { areaKm2 } from "./sphere.ts";

type Shape = Polygon | MultiPolygon;

export interface NamedArea {
  name: string;
  geometry: Shape;
}

export interface Place {
  region: string;
  name: string;
  polygons: Ring[][];
}

/** A point inside a polygon (its pole of inaccessibility, to about a hundredth of its size). */
export function interiorPoint(rings: Ring[]): [number, number] {
  const lons = rings[0]!.map((p) => p[0]!);
  const lats = rings[0]!.map((p) => p[1]!);
  const size = Math.max(Math.max(...lons) - Math.min(...lons), Math.max(...lats) - Math.min(...lats));
  const [lon, lat] = polylabel(rings, Math.max(size / 100, 1e-4));
  return [lon, lat];
}

export function namePlaces(regions: { id: string; name: string; geometry: Shape }[], areas: NamedArea[]): Place[] {
  const boxes = areas.map((a) => box(polygonsOf(a.geometry).flatMap((rings) => rings[0]!)));
  const within = (i: number, [lon, lat]: [number, number]) => {
    const [w, s, e, n] = boxes[i]!;
    return lon >= w && lon <= e && lat >= s && lat <= n && containsPoint(areas[i]!.geometry, [lon, lat]);
  };
  // General first: by area of the named feature.
  const order = areas.map((a, i) => ({ i, km2: areaKm2(a.geometry) })).sort((a, b) => b.km2 - a.km2).map((x) => x.i);
  const places: Place[] = [];
  for (const region of regions) {
    const polygons = polygonsOf(region.geometry);
    if (polygons.length < 2) continue;
    const size = polygons.map((rings) => areaKm2({ type: "Polygon", coordinates: rings }));
    const main = size.indexOf(Math.max(...size));
    const points = polygons.map(interiorPoint);
    const regionName = region.name.toLowerCase();
    const candidates = order.filter((i) => !regionName.includes(areas[i]!.name.toLowerCase()) && !within(i, points[main]!));
    const insideOf = new Map(candidates.map((i) => [i, points.flatMap((p, k) => (within(i, p) ? [k] : []))]));
    const named = new Set<number>([main]);
    const byName = new Map<string, Place>();
    for (const i of candidates) {
      const inside = insideOf.get(i)!.filter((k) => !named.has(k));
      if (inside.length === 0) continue;
      // The most specific feature that takes in all of these parts (candidates run general first).
      const name = areas[candidates.findLast((j) => inside.every((k) => insideOf.get(j)!.includes(k)))!]!.name;
      for (const k of inside) named.add(k);
      const place = byName.get(name) ?? { region: region.id, name, polygons: [] };
      place.polygons.push(...inside.map((k) => polygons[k]!));
      byName.set(name, place);
    }
    places.push(...byName.values());
  }
  return places;
}

function box(points: number[][]): [number, number, number, number] {
  const lons = points.map((p) => p[0]!);
  const lats = points.map((p) => p[1]!);
  return [Math.min(...lons), Math.min(...lats), Math.max(...lons), Math.max(...lats)];
}
