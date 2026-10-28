// Planar geometry helpers for the map pipeline (map units, y down).

import type { MultiPolygon, Polygon, Position } from "geojson";

export type Ring = Position[];

export function ringArea(ring: Ring): number {
  let a = 0;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    a += (ring[j]![0]! + ring[i]![0]!) * (ring[j]![1]! - ring[i]![1]!);
  }
  return Math.abs(a / 2);
}

/** Area of a polygon (outer ring minus holes). */
export function polygonArea(rings: Ring[]): number {
  return rings.reduce((sum, ring, i) => sum + (i === 0 ? 1 : -1) * ringArea(ring), 0);
}

export function polygonsOf(g: Polygon | MultiPolygon): Ring[][] {
  return g.type === "Polygon" ? [g.coordinates] : g.coordinates;
}

function inRing([x, y]: readonly number[], ring: Ring): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i]!;
    const [xj, yj] = ring[j]!;
    if (yi! > y! !== yj! > y! && x! < ((xj! - xi!) * (y! - yi!)) / (yj! - yi!) + xi!) inside = !inside;
  }
  return inside;
}

export function containsPoint(g: Polygon | MultiPolygon, p: readonly number[]): boolean {
  return polygonsOf(g).some(([outer, ...holes]) => inRing(p, outer!) && !holes.some((h) => inRing(p, h)));
}

/** Convex hull of some points (Andrew's monotone chain), counterclockwise as an open ring. */
export function convexHull(points: Position[]): Ring {
  const sorted = [...points].sort((a, b) => a[0]! - b[0]! || a[1]! - b[1]!);
  const cross = (o: Position, a: Position, b: Position) => (a[0]! - o[0]!) * (b[1]! - o[1]!) - (a[1]! - o[1]!) * (b[0]! - o[0]!);
  const half = (list: Position[]) => {
    const out: Position[] = [];
    for (const p of list) {
      while (out.length >= 2 && cross(out[out.length - 2]!, out[out.length - 1]!, p) <= 0) out.pop();
      out.push(p);
    }
    return out.slice(0, -1);
  };
  return sorted.length < 3 ? sorted : [...half(sorted), ...half([...sorted].reverse())];
}

const lerp = (a: Position, b: Position, t: number): Position => [a[0]! + (b[0]! - a[0]!) * t, a[1]! + (b[1]! - a[1]!) * t];

/** A regular n-gon approximating a circle, as a closed ring. */
export function disc([cx, cy]: readonly number[], r: number, n = 20): Ring {
  const ring: Ring = [];
  for (let i = 0; i < n; i++) ring.push([cx! + r * Math.cos((2 * Math.PI * i) / n), cy! + r * Math.sin((2 * Math.PI * i) / n)]);
  return [...ring, ring[0]!];
}

/** Points every `step` along a polyline, starting with its first vertex. */
export function samplePolyline(line: Ring, step: number): Position[] {
  if (line.length === 0) return [];
  const out: Position[] = [line[0]!];
  let carry = 0;
  for (let i = 1; i < line.length; i++) {
    const a = line[i - 1]!;
    const b = line[i]!;
    const len = Math.hypot(b[0]! - a[0]!, b[1]! - a[1]!);
    let d = step - carry;
    for (; d <= len; d += step) out.push(lerp(a, b, d / len));
    carry = len - (d - step);
  }
  return out;
}

/**
 * Intervals where a shape's boundary runs along a line, used to link shapes across the map's seam.
 * `along(p)` returns p's position on the line, or null when p is off it; a boundary segment counts
 * when both of its ends are on the line.
 */
export function edgeSpans(g: Polygon | MultiPolygon, along: (p: Position) => number | null): [number, number][] {
  const spans: [number, number][] = [];
  for (const rings of polygonsOf(g)) {
    for (const ring of rings) {
      for (let i = 1; i < ring.length; i++) {
        const a = along(ring[i - 1]!);
        const b = along(ring[i]!);
        if (a !== null && b !== null && a !== b) spans.push([Math.min(a, b), Math.max(a, b)]);
      }
    }
  }
  return spans;
}

export function spansOverlap(a: [number, number][], b: [number, number][], min = 0.5): boolean {
  return a.some(([a0, a1]) => b.some(([b0, b1]) => Math.min(a1, b1) - Math.max(a0, b0) > min));
}
