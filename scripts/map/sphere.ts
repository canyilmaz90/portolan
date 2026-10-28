// Lon/lat helpers for the map pipeline: true lengths and areas, Mercator for local work, and spherical
// Voronoi cells for the sea zones. Coordinates are [lon, lat] in degrees.

import type { MultiPolygon, Polygon, Position } from "geojson";
import { polygonArea, polygonsOf, type Ring } from "./geom.ts";

const RAD = Math.PI / 180;
/** Kilometres per degree of latitude (and of longitude at the equator), matching haversineKm's 6371 km sphere. */
export const KM_PER_DEG = 6371 * RAD;

/** Mercator y in degree-sized units. Conformal: a small true circle stays a circle, its radius scaled by 1/cos(lat). */
export const mercatorY = (lat: number): number => Math.log(Math.tan(Math.PI / 4 + (lat * RAD) / 2)) / RAD;
export const mercatorLat = (y: number): number => (2 * Math.atan(Math.exp(y * RAD)) - Math.PI / 2) / RAD;

/** Length of a lon/lat segment in km (local equirectangular: fine for the short segments of a coastline). */
export function segmentKm(a: Position, b: Position): number {
  const k = Math.cos(((a[1]! + b[1]!) / 2) * RAD);
  return KM_PER_DEG * Math.hypot((b[0]! - a[0]!) * k, b[1]! - a[1]!);
}

export const lineKm = (line: Position[]): number => line.slice(1).reduce((sum, p, i) => sum + segmentKm(line[i]!, p), 0);

/** Points every `km` along a lon/lat polyline, starting with its first vertex. */
export function sampleKm(line: Position[], km: number): Position[] {
  if (line.length === 0) return [];
  const out: Position[] = [line[0]!];
  let carry = 0;
  for (let i = 1; i < line.length; i++) {
    const [a, b] = [line[i - 1]!, line[i]!];
    const len = segmentKm(a, b);
    let d = km - carry;
    for (; d <= len; d += km) out.push([a[0]! + ((b[0]! - a[0]!) * d) / len, a[1]! + ((b[1]! - a[1]!) * d) / len]);
    carry = len - (d - km);
  }
  return out;
}

/** Area in km² of a lon/lat polygon or multipolygon (outer rings minus holes), via the equal-area sinusoidal projection. */
export function areaKm2(g: Polygon | MultiPolygon): number {
  const sinusoidal = (ring: Ring) => ring.map(([lon, lat]) => [lon! * Math.cos(lat! * RAD), lat!]);
  return polygonsOf(g).reduce((sum, rings) => sum + polygonArea(rings.map(sinusoidal)), 0) * KM_PER_DEG ** 2;
}

type Vec3 = [number, number, number];
const vec = ([lon, lat]: readonly number[]): Vec3 => [
  Math.cos(lat! * RAD) * Math.cos(lon! * RAD),
  Math.cos(lat! * RAD) * Math.sin(lon! * RAD),
  Math.sin(lat! * RAD),
];
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: Vec3): Vec3 => {
  const n = Math.hypot(...a);
  return [a[0] / n, a[1] / n, a[2] / n];
};
const lonLatOf = (v: Vec3): Position => [Math.atan2(v[1], v[0]) / RAD, Math.asin(Math.max(-1, Math.min(1, v[2]))) / RAD];
const wrap = (d: number) => d - 360 * Math.round(d / 360);

/** A cell may reach at most this far (degrees) from its seed; the gnomonic plane can't hold a hemisphere. */
const MAX_REACH = 80;

/** Keep the part of a convex polygon where c0 + cu·u + cv·v >= 0 (Sutherland-Hodgman against one line). */
function clipHalfPlane(poly: [number, number][], c0: number, cu: number, cv: number): [number, number][] {
  const out: [number, number][] = [];
  const f = ([u, v]: [number, number]) => c0 + cu * u + cv * v;
  poly.forEach((cur, i) => {
    const prev = poly[(i + poly.length - 1) % poly.length]!;
    const [fc, fp] = [f(cur), f(prev)];
    const cut = (): [number, number] => [prev[0] + ((cur[0] - prev[0]) * fp) / (fp - fc), prev[1] + ((cur[1] - prev[1]) * fp) / (fp - fc)];
    if (fc >= 0) {
      if (fp < 0) out.push(cut());
      out.push(cur);
    } else if (fp >= 0) out.push(cut());
  });
  return out;
}

/**
 * Spherical Voronoi cells: for each seed, the points nearer to it by great-circle distance than to any other
 * seed, as one closed lon/lat ring. Each cell is computed in the gnomonic projection centered on its seed,
 * where great circles are straight lines, so the cell is convex: a large square cut by one half-plane per
 * other seed. Edges are densified to about `stepDeg` so they follow their great circles in lon/lat.
 *
 * Rings are unwrapped: longitudes run continuously and can pass ±180, so the caller clips copies shifted by
 * ±360 to the map. A cell around a pole is closed along that pole's line (lat ±90), as on the map.
 */
export function sphericalVoronoi(seeds: readonly (readonly [number, number])[], stepDeg = 1): Ring[] {
  const pts = seeds.map(vec);
  const nearest = (p: Vec3) => pts.reduce((best, s, i) => (dot(s, p) > dot(pts[best]!, p) ? i : best), 0);
  const northCell = nearest([0, 0, 1]);
  const southCell = nearest([0, 0, -1]);
  const reach = Math.tan(MAX_REACH * RAD);

  return pts.map((s, i) => {
    const east = Math.abs(s[2]) > 0.999999 ? ([1, 0, 0] as Vec3) : unit(cross([0, 0, 1], s));
    const north = cross(s, east);
    let poly: [number, number][] = [[-reach, -reach], [reach, -reach], [reach, reach], [-reach, reach]];
    pts.forEach((t, j) => {
      if (j === i || poly.length === 0) return;
      // Closer to s than to t: d · (s - t) >= 0, with d = s + u·east + v·north.
      const n: Vec3 = [s[0] - t[0], s[1] - t[1], s[2] - t[2]];
      poly = clipHalfPlane(poly, dot(s, n), dot(east, n), dot(north, n));
    });
    if (poly.length < 3) throw new Error(`seed ${seeds[i]!.join(",")}: empty cell (duplicate seed?)`);
    if (poly.some(([u, v]) => Math.max(Math.abs(u), Math.abs(v)) > reach * 0.999)) {
      throw new Error(`seed ${seeds[i]!.join(",")}: its cell reaches more than ${MAX_REACH}° away; add a seed nearby`);
    }

    const dir = ([u, v]: [number, number]): Vec3 => unit([s[0] + u * east[0] + v * north[0], s[1] + u * east[1] + v * north[1], s[2] + u * east[2] + v * north[2]]);
    const ring: Position[] = [];
    poly.forEach((a, k) => {
      const b = poly[(k + 1) % poly.length]!;
      const steps = Math.max(1, Math.ceil(Math.acos(Math.min(1, dot(dir(a), dir(b)))) / RAD / stepDeg));
      for (let m = 0; m < steps; m++) ring.push(lonLatOf(dir([a[0] + ((b[0] - a[0]) * m) / steps, a[1] + ((b[1] - a[1]) * m) / steps])));
    });
    for (let k = 1; k < ring.length; k++) ring[k]![0] = ring[k - 1]![0]! + wrap(ring[k]![0]! - ring[k - 1]![0]!);

    const first = ring[0]!;
    const last = ring.at(-1)!;
    const closing = last[0]! + wrap(first[0]! - last[0]!);
    const pole = i === northCell ? 90 : i === southCell ? -90 : null;
    if ((Math.abs(closing - first[0]!) > 180) !== (pole !== null)) throw new Error(`seed ${seeds[i]!.join(",")}: cell winds around a pole unexpectedly`);
    if (pole !== null) ring.push([closing, first[1]!], [closing, pole], [first[0]!, pole]);
    ring.push([first[0]!, first[1]!]);
    return ring;
  });
}
