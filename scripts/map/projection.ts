// Equal Earth projection (Šavrič, Patterson & Jenny 2018) in "map units": the equator spans WORLD_WIDTH
// (10 units per degree there), x grows east, y grows south (screen orientation). Equal-area, so Russia
// and Africa look their true relative size. The map covers the whole globe, pole to pole.
//
// The map data is stored in lon/lat and projected around a movable central meridian: the frame (an oval
// with flat poles) stays put while the world turns inside it, like a globe on its axis. Equal Earth is
// pseudocylindrical, so each parallel is a straight row and x is linear in longitude along it:
// x = (lon - centerLon) * parallel(lat).dx. Turning the world is one multiply per vertex.

export const WORLD_WIDTH = 3600;

const A1 = 1.340264;
const A2 = -0.081106;
const A3 = 0.000893;
const A4 = 0.003796;
const M = Math.sqrt(3) / 2;
const RAD = Math.PI / 180;
/** Scale from the unit-sphere formula to map units: x(180°, 0°) = WORLD_WIDTH / 2. */
const K = (WORLD_WIDTH / 2) * ((3 * A1) / (2 * Math.sqrt(3) * Math.PI));

const yOf = (t: number) => t * (A1 + t * t * (A2 + t ** 4 * (A3 + A4 * t * t)));
const dyOf = (t: number) => A1 + t * t * (3 * A2 + t ** 4 * (7 * A3 + 9 * A4 * t * t));

export interface Parallel {
  /** Map y of the parallel. */
  y: number;
  /** Map units per degree of longitude along it: 10 at the equator, about 5.9 at the poles. */
  dx: number;
}

export function parallel(lat: number): Parallel {
  const t = Math.asin(M * Math.sin(lat * RAD));
  return { y: -K * yOf(t), dx: (K * 2 * Math.sqrt(3) * RAD * Math.cos(t)) / (3 * dyOf(t)) };
}

/** Latitude of the parallel at map y (the inverse of parallel(lat).y). */
export function latitudeAt(y: number): number {
  const target = Math.min(Math.max(-y / K, yOf(-Math.PI / 3)), yOf(Math.PI / 3));
  let t = target / A1;
  for (let i = 0; i < 12; i++) {
    const step = (yOf(t) - target) / dyOf(t);
    t -= step;
    if (Math.abs(step) < 1e-12) break;
  }
  return Math.asin(Math.min(1, Math.max(-1, Math.sin(t) / M))) / RAD;
}

/** Longitude in [-180, 180). */
export function wrapLon(lon: number): number {
  return ((((lon + 180) % 360) + 360) % 360) - 180;
}

/** Map point of lon/lat with `centerLon` on the central meridian. */
export function project(lon: number, lat: number, centerLon = 0): [number, number] {
  const p = parallel(lat);
  return [wrapLon(lon - centerLon) * p.dx, p.y];
}

/** Lon/lat at a map point inside the frame (see insideFrame). */
export function unproject(x: number, y: number, centerLon = 0): [number, number] {
  const lat = latitudeAt(y);
  return [wrapLon(centerLon + x / parallel(lat).dx), lat];
}

/** World bounds in map units: [xMin, yTop, xMax, yBottom]. The x extent is the equator's, y runs pole to pole. */
export const WORLD_BOUNDS: readonly [number, number, number, number] = [-WORLD_WIDTH / 2, parallel(90).y, WORLD_WIDTH / 2, parallel(-90).y];

/** Whether a map point is on the globe: between the poles and within 180° of the central meridian. */
export function insideFrame(x: number, y: number): boolean {
  return y >= WORLD_BOUNDS[1] && y <= WORLD_BOUNDS[3] && Math.abs(x) <= 180 * parallel(latitudeAt(y)).dx;
}

/** The frame as a closed ring: the two edge meridians (curved) joined by the flat pole lines. */
export function worldOutline(stepDeg = 1): [number, number][] {
  const east: [number, number][] = [];
  for (let lat = 90; lat > -90; lat -= stepDeg) east.push([180 * parallel(lat).dx, parallel(lat).y]);
  east.push([180 * parallel(-90).dx, parallel(-90).y]);
  const west = east.map(([x, y]): [number, number] => [-x, y]).reverse();
  return [...east, ...west, east[0]!];
}
