// The lands whose counties are filled with their places of 1490: those whose seats are built as towns, Italy with its
// islands. The same polygons as godot/map/settlements.gd's ITALY (a test holds them equal), in lon/lat.

export const ITALY: [number, number][][] = [
  [
    [6.6, 43.5], [6.6, 46.05], [13.7, 46.2], [13.7, 45.8], [13.88, 45.68], [14.22, 45.35], [14.22, 44.7],
    [14.1, 43.5], [15.1, 42.4], [16.2, 42.0], [18.6, 40.3], [18.6, 39.6], [15.8, 37.7], [15.8, 36.5],
    [12.2, 36.5], [12.2, 38.3], [10.6, 42.6], [9.9, 43.6],
  ],
  [[8.0, 38.7], [10.0, 38.7], [10.0, 43.2], [8.0, 43.2]],
];

/** Whether lon/lat lies in the polygon (even-odd, as Godot's is_point_in_polygon). */
export function inPolygon([x, y]: [number, number], poly: [number, number][]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i]!;
    const [xj, yj] = poly[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

export const inRegion = (lonLat: [number, number]): boolean => ITALY.some((poly) => inPolygon(lonLat, poly));

/** Alps or Apennines, for how high people lived the year round: the Alps north of the Po and in the Maritime Alps. */
export const alpine = ([lon, lat]: [number, number]): boolean => lat >= 45.45 || (lat >= 44.0 && lon < 7.9);
