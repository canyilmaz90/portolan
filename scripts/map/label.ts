// Where to put a shape's name on the map: a point inside it, and for long shapes (mountain ranges) the direction
// and length of their main axis, so a label can run along them. Both work in Equal Earth around the shape's own
// longitude, as the renderer shows it when the shape is in view.

import type { MultiPolygon, Polygon } from "geojson";
import polylabel from "polylabel";
import { latitudeAt, parallel, wrapLon } from "./projection.ts";
import { polygonsOf, type Ring } from "./geom.ts";
import { areaKm2 } from "./sphere.ts";

type Shape = Polygon | MultiPolygon;

const round = (v: number) => Math.round(v * 100) / 100;

function biggestPolygon(s: Shape): Ring[] {
  const polygons = polygonsOf(s);
  const size = polygons.map((rings) => areaKm2({ type: "Polygon", coordinates: rings }));
  return polygons[size.indexOf(Math.max(...size))]!;
}

/** The polygon's rings in Equal Earth map units around its middle longitude, and that longitude. */
function projected(rings: Ring[]): { center: number; rings: number[][][] } {
  const lons = rings[0]!.map((p) => p[0]!);
  const center = (lons.reduce((a, b) => Math.min(a, b)) + lons.reduce((a, b) => Math.max(a, b))) / 2;
  return {
    center,
    rings: rings.map((ring) =>
      ring.map(([lon, lat]) => {
        const p = parallel(lat!);
        return [(lon! - center) * p.dx, p.y];
      }),
    ),
  };
}

/** A label point inside the shape's largest polygon (polylabel), as [lon, lat]. */
export function labelPoint(s: Shape): [number, number] {
  const { center, rings } = projected(biggestPolygon(s));
  const [x, y] = polylabel(rings, 0.5);
  const lat = latitudeAt(y);
  return [round(wrapLon(center + x / parallel(lat).dx)), round(lat)];
}

/**
 * The main axis of the shape's largest polygon on the map: its angle in degrees (0 runs east, positive turns
 * clockwise on screen, kept within ±90° so text reads left to right) and its length in map units.
 */
export function mainAxis(s: Shape): { angle: number; length: number } {
  const outer = projected(biggestPolygon(s)).rings[0]!;
  const n = outer.length;
  const mx = outer.reduce((sum, p) => sum + p[0]!, 0) / n;
  const my = outer.reduce((sum, p) => sum + p[1]!, 0) / n;
  let [xx, yy, xy] = [0, 0, 0];
  for (const [x, y] of outer) {
    xx += (x! - mx) ** 2;
    yy += (y! - my) ** 2;
    xy += (x! - mx) * (y! - my);
  }
  const theta = Math.atan2(2 * xy, xx - yy) / 2;
  const [ux, uy] = [Math.cos(theta), Math.sin(theta)];
  const along = outer.map(([x, y]) => (x! - mx) * ux + (y! - my) * uy);
  const length = Math.max(...along) - Math.min(...along);
  return { angle: Math.round((theta * 180) / Math.PI), length: round(length) };
}
