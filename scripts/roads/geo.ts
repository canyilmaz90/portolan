// The map's own coordinates for the roads of Itiner-e, and the ground of Europe and Italy they are kept on.
//
// Itiner-e gives its lines in EPSG:3395 (World Mercator, metres); the map is Miller cylindrical, 8192 x 4096 pixels
// from 84°N, as scripts/map/export.ts writes it and godot/map/world_map.gd's project() draws it. A road is therefore
// unprojected from Mercator to lon/lat, then projected into the map's pixels (the same numbers places/ground.ts uses).

export const WIDTH = 8192;
export const HEIGHT = 4096;
export const LAT_TOP = 84;
const RAD = Math.PI / 180;
/** The Earth's radius as EPSG:3395 and scripts/map/sphere.ts have it. */
const EARTH = 6378137;
/** WGS84's eccentricity: EPSG:3395 is the ellipsoid's Mercator, not the sphere's. */
const ECC = Math.sqrt((1 / 298.257223563) * (2 - 1 / 298.257223563));
const KM = 6371;

const miller = (lat: number): number => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * RAD));
const SCALE = WIDTH / (2 * Math.PI);
const Y_TOP = miller(LAT_TOP);

/** Map pixel of lon/lat (Miller cylindrical, east-west wrapping, 84°N at y = 0). */
export function project(lon: number, lat: number): [number, number] {
  return [((lon + 180) / 360) * WIDTH, (Y_TOP - miller(lat)) * SCALE];
}

/** Lon/lat of a map pixel. */
export function unproject(x: number, y: number): [number, number] {
  const lat = (2.5 * Math.atan(Math.exp(0.8 * (Y_TOP - y / SCALE))) - 0.625 * Math.PI) / RAD;
  return [(x / WIDTH) * 360 - 180, lat];
}

/**
 * Lon/lat of a point in EPSG:3395 (World Mercator) metres, the projection Itiner-e's GeoJSON is in. The ellipsoid's
 * Mercator differs from the sphere's by up to 0.2° of latitude in Europe, so the inverse is WGS84's (iterative),
 * not the spherical formula: else every road sits some 20 km south of its towns.
 */
export function mercatorToLonLat(x: number, y: number): [number, number] {
  const lon = (x / EARTH) / RAD;
  const t = Math.exp(-y / EARTH);
  let lat = Math.PI / 2 - 2 * Math.atan(t);
  for (let i = 0; i < 8; i++) {
    const s = Math.sin(lat);
    lat = Math.PI / 2 - 2 * Math.atan(t * ((1 - ECC * s) / (1 + ECC * s)) ** (ECC / 2));
  }
  return [lon, lat / RAD];
}

/** Great-circle distance in km (haversine, a sphere of 6,371 km, as scripts/map/sphere.ts). */
export function kmBetween(a: [number, number], b: [number, number]): number {
  const dLat = (b[1] - a[1]) * RAD;
  const dLon = (b[0] - a[0]) * RAD;
  const s = Math.sin(dLat / 2) ** 2 + Math.cos(a[1] * RAD) * Math.cos(b[1] * RAD) * Math.sin(dLon / 2) ** 2;
  return 2 * KM * Math.asin(Math.min(1, Math.sqrt(s)));
}

/**
 * Ramer-Douglas-Peucker, in map pixels: the fewest points whose line stays within `tolerance` of the source's. The
 * map's own grid is one pixel, so a quarter pixel (some 200 m in Italy) keeps a road's course and loses only the
 * points its source drew for a finer scale.
 */
export function simplify(points: [number, number][], tolerance: number): [number, number][] {
  if (points.length <= 2) return points.slice();
  const keep = new Uint8Array(points.length);
  keep[0] = keep[points.length - 1] = 1;
  const stack: [number, number][] = [[0, points.length - 1]];
  while (stack.length > 0) {
    const [a, b] = stack.pop()!;
    const [ax, ay] = points[a]!;
    const [bx, by] = points[b]!;
    const dx = bx - ax;
    const dy = by - ay;
    const length = Math.hypot(dx, dy) || 1;
    let worst = 0;
    let at = -1;
    for (let i = a + 1; i < b; i++) {
      const [px, py] = points[i]!;
      const d = Math.abs(dy * px - dx * py + bx * ay - by * ax) / length;
      if (d > worst) {
        worst = d;
        at = i;
      }
    }
    if (worst > tolerance && at > 0) {
      keep[at] = 1;
      stack.push([a, at], [at, b]);
    }
  }
  return points.filter((_, i) => keep[i] === 1);
}

export function inPolygon([x, y]: [number, number], poly: [number, number][]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i]!;
    const [xj, yj] = poly[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/**
 * Europe as Itiner-e's roads are kept: the continent's land from the Atlantic to the Urals and the Caucasus, the
 * Mediterranean coast followed west of the Balkans (so North Africa is out), with the islands of the western and
 * central Mediterranean. A road is kept when one of its points lies in one of these polygons.
 */
export const EUROPE: [number, number][][] = [
  [
    [-25, 72], [45, 72], [45, 46], [40, 46], [35, 45], [30, 45], [29.3, 41.6], [29.1, 40.85], [28.2, 40.85],
    [26.8, 40.55], [26.0, 40.2], [24, 40], [23, 38.5], [20, 39.5], [18.5, 40], [16.5, 39], [16, 38], [15.5, 36.5],
    [12.5, 36.5], [12.5, 38.2], [10, 44], [9, 44.4], [8, 43.8], [7, 43.3], [5, 43.1], [3.5, 42.2], [2.2, 41.25],
    [0.9, 40.4], [0.2, 39.2], [-0.6, 38.2], [-1.0, 37.4], [-2.2, 36.7], [-4, 36.5], [-5.5, 36], [-6.5, 36],
    [-9.5, 36.5], [-25, 36],
  ],
  [[6, 36], [16, 36], [16, 38.8], [6, 38.8]], // Sicily and the Maltese sea
  [[7, 38.5], [10, 38.5], [10, 41.5], [7, 41.5]], // Sardinia
  [[8.3, 41.2], [9.7, 41.2], [9.7, 43.2], [8.3, 43.2]], // Corsica
  [[1, 38.5], [4.5, 38.5], [4.5, 40.2], [1, 40.2]], // the Balearics
  [[21, 36.3], [24.2, 36.3], [24.2, 38.6], [21, 38.6]], // the Peloponnese and Attica
  [[23, 34.5], [26.5, 34.5], [26.5, 35.9], [23, 35.9]], // Crete
];

/**
 * Italy for the counts in the report: the peninsula from the Alps to the Apennines' south, with Sicily and Sardinia
 * (Corsica, Genoa's in 1490, is not Italy). The peninsula's outline is places/region.ts's, the same the map's towns
 * use; the boxes cut Sardinia out of its neighbour.
 */
export const ITALY: [number, number][][] = [
  [
    [6.6, 43.5], [6.6, 46.05], [13.7, 46.2], [13.7, 45.4], [12.6, 44.2], [14.5, 42.3], [16.2, 42.0], [18.6, 40.3],
    [18.6, 39.6], [15.8, 37.7], [15.8, 36.5], [12.2, 36.5], [12.2, 38.3], [10.6, 42.6], [9.9, 43.6],
  ],
  [[8.1, 38.8], [9.9, 38.8], [9.9, 41.3], [8.1, 41.3]], // Sardinia
];

export const inEurope = (lonLat: [number, number]): boolean => EUROPE.some((poly) => inPolygon(lonLat, poly));
export const inItaly = (lonLat: [number, number]): boolean => ITALY.some((poly) => inPolygon(lonLat, poly));
