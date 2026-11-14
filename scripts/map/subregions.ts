// Subregions: the parts of a region. Owned one by one, each has its own land, people and resources (game
// content). A subregion is a group of its region's admin-1 units (the region-map CSVs' subregion columns), or, where
// a unit is too big to be one or a border of the start date runs through it, a share of it: a unit marked "split" is cut between
// named seed points (data/map/subregion-splits.json), each taking the part nearest it. Where the unit has districts
// (districts.ts), each district goes whole to its nearest seed, or to the seed that names it, so the cut follows
// district borders; only land no district covers is cut by distance alone. Remote land with no units of its own
// (the Azores) is cut by distance, keyed by its region id.
// Cutting leaves strays: a seed's share of land the districts don't cover, or a district nearest a seed whose other
// land lies elsewhere, can fall inside a neighbor's land. A stray goes to the subregion it borders most (strays),
// before regions are made of the subregions, so a region never has a scrap of land inside another. A piece is also
// what hangs on its subregion by a thread: a spike or lobe joined to the rest across less than PINCH_KM (districts
// and admin-1 units were drawn apart, and where their lines disagree a unit runs a hair's breadth into its
// neighbors), cut off there (splitPinches) and judged as any other piece.
// The shapes are then fitted to the land the map draws: cut to their region's final land (islands dropped, remote
// land moved away), and land no subregion covers (an atoll group's outline, remote land joining this region) goes
// to the nearest subregion of its region, then to the one it borders most if that left it astray.

import { Delaunay } from "d3-delaunay";
import type { Feature, FeatureCollection, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import { feature } from "topojson-client";
import type { GeometryCollection, GeometryObject, Topology } from "topojson-specification";
import { type District, districtsOf } from "./districts.ts";
import { containsPoint, polygonsOf } from "./geom.ts";
import { haversineKm, type MappingRow, SPLIT, toCsv } from "./lib.ts";
import { ADMIN1 } from "./paths.ts";
import { interiorPoint } from "./places.ts";
import { areaKm2, KM_PER_DEG, lineKm } from "./sphere.ts";

type Shape = Polygon | MultiPolygon;
type Part = Feature<Shape, { id: string; region: string }>;

/**
 * A piece of a subregion lying apart from its main one (the one with a seat, else its largest) is a stray if it has
 * no seat, is smaller than the main piece, and this much of its outline is others' land...
 */
const ENCLOSED = 0.9;
/** ...or, under MAX_STRAY_KM2, if it is smaller than this share of the main piece and half its outline is others' land... */
const STRAY_SHARE = 0.5;
const HALF_LAND = 0.5;
/** ...or it is smaller than this (km²): a sliver along a coast. */
const SLIVER_KM2 = 50;
/**
 * A stray this big (km²) or bigger must be enclosed, and goes only to a neighbor of its own realm: past this size,
 * where it goes is a matter of who held it, not of drawing.
 */
const MAX_STRAY_KM2 = 1000;
/** A piece this near one of its subregion's seats (km) has it: content places its seats to the map's finest lines. */
const SEAT_KM = 3;
/**
 * Two stretches of a polygon's outline this near each other (km), with at least PINCH_APART_KM of outline between
 * them either way round, pinch it: it is cut in two there.
 */
const PINCH_KM = 1.2;
const PINCH_APART_KM = 6;
/**
 * What a pinch cuts off is a piece of its own only if it is thinner than this (km: twice its area over its outline):
 * a spike or a sliver. A lobe behind a narrow waist is its subregion's land as before, and so is a thin bridge
 * between two lobes.
 */
const THIN_KM = 2.5;
/** The most cuts one polygon takes (each round cuts every polygon once). */
const PINCH_ROUNDS = 6;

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
   * The region (a starting province) it belongs to, where a border of the start date runs through the unit; otherwise its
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

/** A stray piece of a subregion, handed to the neighbor it borders most. */
export interface Stray {
  from: string;
  to: string;
  km2: number;
  /** A point inside it, [lon, lat]. */
  at: [number, number];
  geometry: MultiPolygon;
}

/** Whether a point is inside a shape or within `km` of its outline (local equirectangular distances). */
function withinKm(g: Shape, at: readonly number[], km: number): boolean {
  if (containsPoint(g, at)) return true;
  const k = Math.cos((at[1]! * Math.PI) / 180);
  const deg = km / KM_PER_DEG;
  for (const rings of polygonsOf(g)) {
    for (const ring of rings) {
      for (let i = 1; i < ring.length; i++) {
        const [ax, ay] = [(ring[i - 1]![0]! - at[0]!) * k, ring[i - 1]![1]! - at[1]!];
        const [bx, by] = [(ring[i]![0]! - at[0]!) * k, ring[i]![1]! - at[1]!];
        if (Math.min(ax, bx) > deg || Math.max(ax, bx) < -deg || Math.min(ay, by) > deg || Math.max(ay, by) < -deg) continue;
        const [dx, dy] = [bx - ax, by - ay];
        const t = Math.max(0, Math.min(1, -(ax * dx + ay * dy) / (dx * dx + dy * dy || 1)));
        if (Math.hypot(ax + t * dx, ay + t * dy) <= deg) return true;
      }
    }
  }
  return false;
}

const pointKey = (p: Position) => `${p[0]},${p[1]}`;

/**
 * Where a ring is pinched most, between stretches of border (`border` holds the points polygons share: a coast
 * pinched by an inlet or a spit is the land's own shape): a vertex `p`, and the point `q` nearest it on the stretch
 * from `a` to `b` across the pinch, the way from `p` to `q` running inside the ring.
 */
function pinchOf(ring: Position[], border: Set<string>): { p: Position; a: Position; b: Position; q: Position } | null {
  const n = ring.length - 1;
  if (n < 4) return null;
  const shared = ring.map((p) => border.has(pointKey(p)));
  if (shared.filter(Boolean).length < 4) return null;
  const k = Math.cos(ring[0]![1]! * RAD) * KM_PER_DEG;
  const xy = ring.map(([lon, lat]) => [lon! * k, lat! * KM_PER_DEG] as [number, number]);
  const along = [0];
  let turning = 0;
  for (let i = 0; i < n; i++) {
    along.push(along[i]! + Math.hypot(xy[i + 1]![0] - xy[i]![0], xy[i + 1]![1] - xy[i]![1]));
    turning += xy[i]![0] * xy[i + 1]![1] - xy[i + 1]![0] * xy[i]![1];
  }
  const total = along[n]!;
  if (total < 2 * PINCH_APART_KM) return null;
  // Each stretch of border in the cells it runs through.
  const cells = new Map<number, number[]>();
  const cell = (x: number, y: number) => Math.floor((x - xy[0]![0]) / PINCH_KM) * 100_003 + Math.floor((y - xy[0]![1]) / PINCH_KM);
  for (let j = 0; j < n; j++) {
    if (!shared[j] || !shared[j + 1]) continue;
    const steps = Math.max(1, Math.ceil((along[j + 1]! - along[j]!) / (PINCH_KM / 2)));
    let last = Number.NaN;
    for (let step = 0; step <= steps; step++) {
      const t = step / steps;
      const key = cell(xy[j]![0] + t * (xy[j + 1]![0] - xy[j]![0]), xy[j]![1] + t * (xy[j + 1]![1] - xy[j]![1]));
      if (key === last) continue;
      last = key;
      const list = cells.get(key);
      if (list) {
        if (list[list.length - 1] !== j) list.push(j);
      } else cells.set(key, [j]);
    }
  }
  // The angle from `u` round to `v`, the way the ring's inside lies as it runs.
  const round = (ux: number, uy: number, vx: number, vy: number) => {
    const angle = Math.atan2(ux * vy - uy * vx, ux * vx + uy * vy) * (turning > 0 ? 1 : -1);
    return angle < 0 ? angle + 2 * Math.PI : angle;
  };
  let best: { i: number; j: number; t: number; apart: number } | null = null;
  for (let i = 0; i < n; i++) {
    if (!shared[i]) continue;
    const [px, py] = xy[i]!;
    const [before, after] = [xy[(i + n - 1) % n]!, xy[i + 1]!];
    for (let dx = -1; dx <= 1; dx++) {
      for (let dy = -1; dy <= 1; dy++) {
        for (const j of cells.get(cell(px + dx * PINCH_KM, py + dy * PINCH_KM)) ?? []) {
          const [ax, ay] = xy[j]!;
          const [ex, ey] = [xy[j + 1]![0] - ax, xy[j + 1]![1] - ay];
          const t = Math.max(0, Math.min(1, ((px - ax) * ex + (py - ay) * ey) / (ex * ex + ey * ey || 1)));
          const [qx, qy] = [ax + t * ex - px, ay + t * ey - py];
          const gap = Math.hypot(qx, qy);
          if (gap >= PINCH_KM) continue;
          const between = Math.abs(along[j]! + t * (along[j + 1]! - along[j]!) - along[i]!);
          const apart = Math.min(between, total - between);
          if (apart < PINCH_APART_KM || (best !== null && apart <= best.apart)) continue;
          // Across the ring's inside, not across a notch in it: between the way on and the way back, at `p`.
          const inside = gap === 0 || round(after[0] - px, after[1] - py, qx, qy) < round(after[0] - px, after[1] - py, before[0] - px, before[1] - py);
          if (inside) best = { i, j, t, apart };
        }
      }
    }
  }
  if (best === null) return null;
  const [a, b] = [ring[best.j]!, ring[best.j + 1]!];
  const q = best.t === 0 ? a : best.t === 1 ? b : [a[0]! + best.t * (b[0]! - a[0]!), a[1]! + best.t * (b[1]! - a[1]!)];
  return { p: ring[best.i]!, a, b, q };
}

/**
 * The parts' polygons, each cut in two wherever its outline pinches between borders (pinchOf; `border` holds the
 * points polygons share), again until none does. A cut runs from a vertex to the nearest point across the pinch;
 * that point becomes a vertex of every polygon with that stretch in its outline, so neighbors keep sharing their
 * borders point for point. Null if nothing is pinched.
 */
export function splitPinches(parts: Part[], border: Set<string>): Part[] | null {
  let polygons = parts.flatMap((part) => polygonsOf(part.geometry).map((rings) => ({ properties: part.properties, rings })));
  const same = (u: Position, v: Position) => u[0] === v[0] && u[1] === v[1];
  const stretch = (u: Position, v: Position) => (u[0]! < v[0]! || (u[0] === v[0] && u[1]! < v[1]!) ? `${u[0]},${u[1]},${v[0]},${v[1]}` : `${v[0]},${v[1]},${u[0]},${u[1]}`);
  let cuts = 0;
  for (let round = 0; round < PINCH_ROUNDS; round++) {
    const pinches = polygons.map(({ rings }) => pinchOf(rings[0]!, border));
    if (pinches.every((pinch) => pinch === null)) break;
    const added = new Map<string, Position[]>();
    for (const pinch of pinches) {
      if (pinch === null || same(pinch.q, pinch.a) || same(pinch.q, pinch.b)) continue;
      const key = stretch(pinch.a, pinch.b);
      added.set(key, [...(added.get(key) ?? []), pinch.q]);
      border.add(pointKey(pinch.q));
    }
    const withAdded = (ring: Position[]): Position[] => {
      const out: Position[] = [ring[0]!];
      for (let i = 1; i < ring.length; i++) {
        const [u, v] = [ring[i - 1]!, ring[i]!];
        const points = added.get(stretch(u, v));
        if (points) {
          const from = (q: Position) => Math.hypot(q[0]! - u[0]!, q[1]! - u[1]!);
          for (const q of [...points].sort((a, b) => from(a) - from(b))) if (!same(q, out[out.length - 1]!) && !same(q, v)) out.push(q);
        }
        out.push(v);
      }
      return out;
    };
    polygons = polygons.flatMap(({ properties, rings }, index) => {
      const [outer, ...holes] = added.size ? rings.map(withAdded) : rings;
      const pinch = pinches[index];
      if (!pinch) return [{ properties, rings: [outer!, ...holes] }];
      const open = outer!.slice(0, -1);
      const [i, j] = [open.findIndex((v) => same(v, pinch.p)), open.findIndex((v) => same(v, pinch.q))].sort((a, b) => a - b) as [number, number];
      if (i < 0 || i === j) return [{ properties, rings: [outer!, ...holes] }];
      cuts++;
      const halves = [
        [...open.slice(i, j + 1), open[i]!],
        [...open.slice(j), ...open.slice(0, i + 1), open[j]!],
      ];
      // Each hole to the half it lies in.
      return halves.map((half, side) => ({
        properties,
        rings: [half, ...holes.filter((hole) => containsPoint({ type: "Polygon", coordinates: [halves[0]!] }, hole[0]!) === (side === 0))],
      }));
    });
  }
  if (cuts === 0) return null;
  return polygons.map(({ properties, rings }) => ({ type: "Feature", properties, geometry: { type: "Polygon", coordinates: rings } }));
}

const arcsOf = (g: GeometryObject) => ("arcs" in g ? (g.arcs as number[][] | number[][][]).flat(2) : []).map((a) => (a < 0 ? ~a : a));

/**
 * Hands each subregion's stray pieces (see ENCLOSED and the rest) to the neighbor it shares the most border with:
 * with `sameRegion`, only to one of its own region, which leaves the regions' land as it was. Islands, which border
 * no one, stay. Polygons of one subregion that share a border count as one piece, whichever parts they came in,
 * unless all they share is a pinch and one of them is thin (THIN_KM) and touches nothing else of its subregion: a
 * spike's end (splitPinches cuts every polygon at its pinches first). `seats` are the
 * subregions' seed points: the piece with one is never a stray. `realms` gives each region's holder, for big pieces.
 */
export async function dropStrays(
  parts: Part[],
  {
    sameRegion = false,
    seats = new Map<string, [number, number][]>(),
    realms = new Map<string, string>(),
  }: { sameRegion?: boolean; seats?: Map<string, [number, number][]>; realms?: Map<string, string> } = {},
): Promise<{ parts: Part[]; strays: Stray[] }> {
  const topology = async (features: Part[]) => {
    const out = await mapshaper.applyCommands("-i parts.json snap -explode -o format=topojson no-quantization out.json", {
      "parts.json": { type: "FeatureCollection", features },
    });
    return JSON.parse(String(out["out.json"])) as Topology;
  };
  let topo = await topology(parts);
  // Cut at the pinches between borders (the arcs two polygons share), and built again if any were.
  const uses = new Map<number, number>();
  for (const g of (Object.values(topo.objects)[0] as GeometryCollection).geometries) for (const a of new Set(arcsOf(g))) uses.set(a, (uses.get(a) ?? 0) + 1);
  const border = new Set<string>();
  for (const [a, count] of uses) if (count > 1) for (const p of topo.arcs[a]!) border.add(pointKey(p));
  const split = splitPinches(parts, border);
  if (split) topo = await topology(split);
  const geoms = (Object.values(topo.objects)[0] as GeometryCollection<{ id: string; region: string }>).geometries.filter((g) => g.type);
  const shapes = geoms.map((g) => (feature(topo, g) as Part).geometry);
  const area = shapes.map(areaKm2);
  const arcKm = topo.arcs.map((arc) => lineKm(arc));
  const arcs = geoms.map((g) => [...new Set(arcsOf(g))]);
  const users = new Map<number, number[]>();
  arcs.forEach((list, i) => list.forEach((a) => users.set(a, [...(users.get(a) ?? []), i])));
  const outline = arcs.map((list) => list.reduce((sum, a) => sum + arcKm[a]!, 0));
  // Border between polygons, by pair: [i, j, km] with i < j.
  const pairs = new Map<string, [number, number, number]>();
  for (const [a, list] of users) {
    for (const i of list) for (const j of list) if (i < j) {
      const key = `${i},${j}`;
      const pair = pairs.get(key) ?? [i, j, 0];
      pair[2] += arcKm[a]!;
      pairs.set(key, pair);
    }
  }
  const borders: [number, number][][] = geoms.map(() => []);
  for (const [i, j, km] of pairs.values()) {
    borders[i]!.push([j, km]);
    borders[j]!.push([i, km]);
  }
  const props = geoms.map((g) => g.properties as { id: string; region: string });
  const id = props.map((p) => p.id);
  const regionOf = new Map(props.map((p) => [p.id, p.region]));
  const was = [...id];
  const seated = shapes.map((g, i) => (seats.get(id[i]!) ?? []).some((at) => withinKm(g, at, SEAT_KM)));
  const thin = shapes.map((_, i) => (2 * area[i]!) / (outline[i]! || 1) < THIN_KM);
  // A polygon that has moved is one with whatever it touches of the subregion it's in, pinch or no pinch (it can
  // only move on with it, never back and forth).
  const hasMoved = geoms.map(() => false);
  for (let changed = true; changed; ) {
    changed = false;
    // Pieces: polygons of one subregion joined by their borders.
    const piece = geoms.map((_, i) => i);
    const root = (i: number): number => (piece[i] === i ? i : (piece[i] = root(piece[i]!)));
    // A thin polygon that hangs on one other of its subregion by a pinch is a piece of its own: a spike's end (cut
    // off, it leaves the next stretch of the spike as the end). One between two others is a bridge, and stays.
    const ties = geoms.map(() => 0);
    for (const [i, j] of pairs.values()) {
      if (id[i] === id[j]) {
        ties[i]!++;
        ties[j]!++;
      }
    }
    const end = (i: number) => thin[i]! && ties[i]! <= 1 && !hasMoved[i];
    for (const [i, j, km] of pairs.values()) {
      if (id[i] === id[j] && (km > PINCH_KM || !(end(i) || end(j)))) piece[root(i)] = root(j);
    }
    const members = new Map<number, number[]>();
    geoms.forEach((_, i) => members.set(root(i), [...(members.get(root(i)) ?? []), i]));
    const pieceArea = new Map([...members].map(([r, list]) => [r, list.reduce((sum, i) => sum + area[i]!, 0)]));
    const hasSeat = new Map([...members].map(([r, list]) => [r, list.some((i) => seated[i] && id[i] === was[i])]));
    const rank = (r: number) => (hasSeat.get(r) ? 1e12 : 0) + pieceArea.get(r)!;
    const largest = new Map<string, number>();
    for (const [r, list] of members) {
      const sub = id[list[0]!]!;
      const best = largest.get(sub);
      if (best === undefined || rank(r) > rank(best) || (rank(r) === rank(best) && r < best)) largest.set(sub, r);
    }
    for (const [r, list] of [...members].sort((a, b) => pieceArea.get(a[0])! - pieceArea.get(b[0])! || a[0] - b[0])) {
      const sub = id[list[0]!]!;
      if (largest.get(sub) === r || hasSeat.get(r) || list.some((i) => id[i] !== sub)) continue; // a main piece, or already moved
      const inside = new Set(list);
      const shared = new Map<string, number>();
      let own = 0;
      for (const i of list) {
        for (const [j, km] of borders[i]!) {
          if (inside.has(j)) own += km;
          else shared.set(id[j]!, (shared.get(id[j]!) ?? 0) + km);
        }
      }
      shared.delete(sub);
      const land = [...shared.values()].reduce((sum, km) => sum + km, 0);
      if (land === 0) continue; // an island
      const km2 = pieceArea.get(r)!;
      const main = pieceArea.get(largest.get(sub)!)!;
      const share = land / (list.reduce((sum, i) => sum + outline[i]!, 0) - own);
      const big = km2 >= MAX_STRAY_KM2;
      const stray = km2 < main && (share >= ENCLOSED || (!big && km2 < STRAY_SHARE * main && (share >= HALF_LAND || km2 < SLIVER_KM2)));
      if (!stray) continue;
      const realm = (sub: string) => realms.get(regionOf.get(sub)!) ?? "";
      const to = [...shared]
        .filter(([other]) => !sameRegion || regionOf.get(other) === regionOf.get(sub))
        .filter(([other]) => !big || realm(other) === realm(sub))
        .sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1))[0]?.[0];
      if (!to) continue;
      for (const i of list) {
        id[i] = to;
        hasMoved[i] = true;
      }
      changed = true;
    }
  }
  // What moved, as connected pieces from one subregion to another (a piece may have passed through a third).
  const moved = geoms.map((_, i) => i);
  const top = (i: number): number => (moved[i] === i ? i : (moved[i] = top(moved[i]!)));
  for (const [i, j] of pairs.values()) if (was[i] === was[j] && id[i] === id[j]) moved[top(i)] = top(j);
  const groups = new Map<number, number[]>();
  geoms.forEach((_, i) => {
    if (was[i] !== id[i]) groups.set(top(i), [...(groups.get(top(i)) ?? []), i]);
  });
  const strays = [...groups.values()].map((list): Stray => {
    const big = list.reduce((a, b) => (area[b]! > area[a]! ? b : a));
    return {
      from: was[big]!,
      to: id[big]!,
      km2: Math.round(list.reduce((sum, i) => sum + area[i]!, 0)),
      at: interiorPoint(polygonsOf(shapes[big]!)[0]!),
      geometry: { type: "MultiPolygon", coordinates: list.flatMap((i) => polygonsOf(shapes[i]!)) },
    };
  });
  return {
    parts: shapes.map((geometry, i) => ({ type: "Feature", properties: { id: id[i]!, region: regionOf.get(id[i]!)! }, geometry })),
    strays,
  };
}

/** The subregions' land before it is fitted to the map: each a group of units or seeds' shares of units, strays dropped. */
export interface CutSubregions {
  parts: Part[];
  names: Map<string, string>;
  /** The region of each subregion: its units' row's, or its seed's. */
  regionOf: Map<string, string>;
  /** Each subregion's seats: its seed points, and the known seats given. */
  seats: Map<string, [number, number][]>;
  strays: Stray[];
  problems: string[];
}

/**
 * `known` are seats besides the seeds' points: the content's places, whose land a stray rule must not move; `realms`
 * the regions' holders in the content.
 */
export async function cutSubregions(
  mapping: MappingRow[],
  splits: Splits,
  districts: Map<string, District[]> = new Map(),
  known: Map<string, [number, number][]> = new Map(),
  realms: Map<string, string> = new Map(),
): Promise<CutSubregions> {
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
  for (const r of splitRows) if (!splits[r.adm1_code]) problems.push(`${r.adm1_code} (${r.adm1_name}) is marked split but has no seeds in subregion-splits.json`);

  // Grouped units, dissolved; then each unit cut between its seeds.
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
  const seats = new Map([...known].map(([id, points]) => [id, [...points]]));
  for (const r of splitRows) for (const s of splits[r.adm1_code] ?? []) seats.set(s.id, [...(seats.get(s.id) ?? []), s.at]);
  const { parts, strays } = await dropStrays(features, { seats, realms });
  return { parts, names, regionOf: regionOfSub, seats, strays, problems };
}

export async function subregionShapes(
  cut: CutSubregions,
  mapping: MappingRow[],
  splits: Splits,
  land: FeatureCollection<Shape, { id: string }>,
): Promise<{ shapes: FeatureCollection<Shape, SubregionProps>; names: Map<string, string>; strays: Stray[]; problems: string[] }> {
  const problems = [...cut.problems];
  const names = new Map(cut.names);
  const splitRows = mapping.filter((r) => r.subregion_id === SPLIT);
  const rowRegions = new Set(mapping.map((r) => r.region_id));
  for (const key of Object.keys(splits)) {
    if (!splitRows.some((r) => r.adm1_code === key) && (rowRegions.has(key) || !land.features.some((f) => f.properties.id === key))) {
      problems.push(`subregion-splits.json: "${key}" is neither a unit marked split nor remote land with no units`);
    }
  }
  // Remote land with no units of its own, cut between its seeds.
  const features = [...cut.parts];
  for (const region of land.features) {
    const seeds = rowRegions.has(region.properties.id) ? undefined : splits[region.properties.id];
    if (!seeds) continue;
    for (const s of seeds) {
      const known = cut.regionOf.get(s.id);
      if (known !== undefined && known !== region.properties.id) problems.push(`subregion ${s.id} (${region.properties.id}) is in both ${known} and ${region.properties.id}`);
      if (names.has(s.id) && names.get(s.id) !== s.name) problems.push(`subregion ${s.id} is named both "${names.get(s.id)}" and "${s.name}"`);
      names.set(s.id, s.name);
    }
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
  // Each subregion's anchor is in its largest part.
  const largest = new Map<string, { region: string; geometry: Shape; km2: number }>();
  for (const f of features) {
    const km2 = areaKm2(f.geometry);
    if ((largest.get(f.properties.id)?.km2 ?? -1) < km2) largest.set(f.properties.id, { region: f.properties.region, geometry: f.geometry, km2 });
  }
  const anchors = new Map([...largest].map(([id, l]) => [id, { region: l.region, at: anchor(l.geometry) }]));
  const withSubregions = new Set(features.map((f) => f.properties.region));
  const fitted: Part[] = [];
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
  const kept = await dropStrays(fitted, { sameRegion: true, seats: cut.seats });
  const dissolved = await mapshaper.applyCommands('-i subs.json -dissolve2 id copy-fields=region -each "km2=Math.round(this.area / 1e6)" -o format=geojson out.json', {
    "subs.json": { type: "FeatureCollection", features: kept.parts },
  });
  const shapes = JSON.parse(String(dissolved["out.json"])) as FeatureCollection<Shape, SubregionProps>;
  shapes.features.sort((a, b) => (a.properties.id < b.properties.id ? -1 : 1));
  for (const id of names.keys()) if (!shapes.features.some((f) => f.properties.id === id)) problems.push(`subregion ${id} has no land left on the map`);
  return { shapes, names, strays: [...cut.strays, ...kept.strays], problems };
}
