// Content against the map, where a province is a region and a county a subregion:
// - every content province is a playable map region of the same name, with exactly the map's subregions as its
//   counties (same ids and names: counties are drawn on the map, described in content); with `complete`, every
//   playable map region has its province;
// - every county's seat, harbor and landmarks lie inside its land, and a harbor is on the sea (its county has a coast
//   and it is within PORT_KM of coastal waters);
// - every resource can be produced by some building;
// - every banner's figures are in data/flags/charges.json.
// Warnings are for gaps that are fine while the world is being authored: a resource no county has yet.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Feature, MultiPolygon, Polygon } from "geojson";
import { feature } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import type { MapMeta } from "../map/meta.ts";
import { containsPoint, polygonsOf } from "../map/geom.ts";
import type { Arms } from "../flags/arms.ts";
import type { Content } from "./load.ts";

const FIGURES = join(import.meta.dirname, "../../data/flags/charges.json");

/** How far a harbor may be from the sea (the edge of coastal waters), km: far enough for the great river and estuary ports (London, Bruges, Lübeck, Seville). */
const PORT_KM = 25;

export function contentProblems(world: Content, meta: MapMeta, topo: Topology, complete = true): { errors: string[]; warnings: string[] } {
  const errors: string[] = [];
  const warnings: string[] = [];
  const shapes = new Map(
    (topo.objects.subregions as GeometryCollection).geometries.map((g) => [
      (g.properties as { id: string }).id,
      (feature(topo, g) as Feature<Polygon | MultiPolygon>).geometry,
    ]),
  );
  const toSea = seaDistance(topo);
  for (const id of world.provinceIds) {
    const province = world.provinces[id]!;
    const onMap = meta.regions.find((r) => r.id === id);
    if (!onMap) {
      errors.push(`province "${id}" is not on the map`);
      continue;
    }
    if (!onMap.playable) errors.push(`province "${id}" is unplayable on the map`);
    if (onMap.name !== province.name) errors.push(`province "${id}" is "${province.name}" here but "${onMap.name}" on the map`);
    const mapSubs = meta.subregions.filter((s) => s.region === id);
    for (const s of mapSubs) if (!province.counties.some((c) => c.id === s.id)) errors.push(`${province.name}: county "${s.id}" (${s.name}) is on the map but not in its content`);
    for (const county of province.counties) {
      const onMapSub = mapSubs.find((s) => s.id === county.id);
      if (!onMapSub) {
        errors.push(`${province.name}: county "${county.id}" is not one of its subregions on the map`);
        continue;
      }
      if (onMapSub.name !== county.name) errors.push(`county "${county.id}" is "${county.name}" here but "${onMapSub.name}" on the map`);
      if (!Number.isInteger(county.walls) || county.walls < 0 || county.walls > 3) errors.push(`county "${county.id}" has invalid walls "${county.walls}" (must be 0 to 3)`);
      if (typeof county.wallsSource !== "string" || county.wallsSource.trim().length === 0) errors.push(`county "${county.id}" has no wallsSource`);
      const shape = shapes.get(county.id)!;
      const places = [
        { id: `${county.id}'s seat`, lonLat: county.seat },
        ...(county.port ? [{ id: `${county.id}'s harbor`, lonLat: county.port }] : []),
        ...(county.landmarks ?? []),
      ];
      for (const place of places) {
        if (containsPoint(shape, place.lonLat)) continue;
        const near = nearestInside(shape, place.lonLat);
        errors.push(`"${place.id}" at [${place.lonLat.join(", ")}] is outside ${county.name} (${province.name})${near ? `; the nearest point inside is [${near.join(", ")}]` : ""}`);
      }
      if (county.port) {
        const km = toSea(county.port);
        if (!onMapSub.coastal) errors.push(`${county.name} has a harbor but no coast`);
        else if (km > PORT_KM) errors.push(`${county.name}'s harbor at [${county.port.join(", ")}] is ${Math.round(km)} km from the sea`);
      }
    }
  }
  if (complete) for (const r of meta.regions) if (r.playable && !world.provinces[r.id]) errors.push(`map region "${r.id}" (${r.name}) has no province in content`);
  // Every nation flies a banner of figures known to data/flags/charges.json, in a color apart from the pale grey of land
  // no state holds and from its neighbors'.
  const figures = new Set((JSON.parse(readFileSync(FIGURES, "utf8")) as { id: string }[]).map((f) => f.id));
  const charges = (arms: Arms): string[] => [
    ...(arms.charges ?? []).map((c) => c.charge),
    ...(arms.parts?.arms ?? []).flatMap(charges),
    ...(arms.inescutcheon ? charges(arms.inescutcheon) : []),
  ];
  const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const distance = (a: number[], b: number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!);
  const STATELESS = [214, 211, 204];
  for (const id of world.nationIds) {
    const n = world.nations[id]!;
    if (!n.flag) errors.push(`nation "${id}" has no banner (flag)`);
    else for (const c of charges(n.flag as Arms)) if (!figures.has(c)) errors.push(`nation "${id}": its banner's figure "${c}" isn't in data/flags/charges.json`);
    const [r, g, b] = rgb(n.color);
    const [max, min] = [Math.max(r!, g!, b!), Math.min(r!, g!, b!)];
    if ((max - min < 30 && max > 150) || distance([r!, g!, b!], STATELESS) < 60) errors.push(`nation "${id}": color ${n.color} is too near the pale grey of land no state holds`);
  }
  if (complete) {
    const holderOf = new Map(world.countyIds.map((c) => [c, world.provinces[world.counties[c]!.province]!.holder]));
    const close = new Set<string>();
    for (const sub of meta.subregions) {
      const a = holderOf.get(sub.id);
      for (const n of sub.neighbors) {
        const b = holderOf.get(n);
        if (!a || !b || a >= b) continue;
        if (distance(rgb(world.nations[a]!.color), rgb(world.nations[b]!.color)) < 40) close.add(`${a} and ${b}`);
      }
    }
    for (const pair of close) warnings.push(`neighbors ${pair} have nearly the same color`);
  }
  const produced = new Set(world.buildingIds.flatMap((b) => world.buildings[b]!.produces?.resource ?? []));
  for (const r of world.resourceIds) if (!produced.has(r)) errors.push(`no building produces resource "${r}"`);
  const found = new Set(world.countyIds.flatMap((c) => (world.counties[c]!.resources ?? []).map((r) => r.id)));
  const missing = world.resourceIds.filter((r) => !found.has(r));
  if (missing.length > 0) warnings.push(`no county has ${missing.join(", ")} yet`);
  return { errors, warnings };
}

/** The nearest point inside a shape on a 0.005° grid within 0.15° (about 15 km), for fixing a place that's just outside. */
function nearestInside(shape: Polygon | MultiPolygon, [lon, lat]: readonly number[]): [number, number] | null {
  let best: { p: [number, number]; d: number } | null = null;
  for (let j = -30; j <= 30; j++) {
    for (let i = -30; i <= 30; i++) {
      const p: [number, number] = [Math.round((lon! + i * 0.005) * 1000) / 1000, Math.round((lat! + j * 0.005) * 1000) / 1000];
      const d = Math.hypot(i * Math.cos((lat! * Math.PI) / 180), j);
      if ((!best || d < best.d) && containsPoint(shape, p)) best = { p, d };
    }
  }
  return best?.p ?? null;
}

/** Km from a point to the nearest edge of coastal waters (in a local flat projection, which is plenty this close). */
function seaDistance(topo: Topology): (p: readonly number[]) => number {
  const rings: number[][][] = [];
  for (const g of (topo.objects.waters as GeometryCollection).geometries) {
    const shape = (feature(topo, g) as Feature<Polygon | MultiPolygon>).geometry;
    for (const polygon of polygonsOf(shape)) rings.push(...polygon);
  }
  return ([lon, lat]) => {
    const k = Math.cos((lat! * Math.PI) / 180);
    const at = ([x, y]: number[]) => [(x! - lon!) * k * 111.32, (y! - lat!) * 111.32] as const;
    let best = Infinity;
    for (const ring of rings) {
      for (let i = 1; i < ring.length; i++) {
        const [a, b] = [ring[i - 1]!, ring[i]!];
        if (Math.abs(a[1]! - lat!) > 1 || Math.abs(a[0]! - lon!) > 1.5) continue;
        const [ax, ay] = at(a);
        const [bx, by] = at(b);
        const [dx, dy] = [bx - ax, by - ay];
        const t = Math.max(0, Math.min(1, -(ax * dx + ay * dy) / (dx * dx + dy * dy || 1)));
        best = Math.min(best, Math.hypot(ax + t * dx, ay + t * dy));
      }
    }
    return best;
  };
}
