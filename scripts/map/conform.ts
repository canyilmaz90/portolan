// The coast as the terrain draws it, as outlines. The terrain's shore is where the coast field (one value a pixel,
// read with bilinear filtering) crosses 0, and up close a pixel spans a hundred screen pixels: the counties' own
// coasts, finer than a pixel, then wander off the drawn shore. So export.ts cuts the counties to these outlines,
// and every map mode, border and fill shares the one coast.

/** A closed ring in the image's pixels (x east, y south), its last point not repeating its first. */
export type Ring = [number, number][];

/**
 * The outlines where `value` crosses 0, `value(x, y)` the field at the center of pixel (x, y) (x wrapping at `width`;
 * rows outside 0..height - 1 are read as -1, so land at the top or bottom edge closes there). Between centers the
 * field is bilinear, as a GPU samples it, and each pixel is cut `sub` times either way so the outline follows the
 * curve the bilinear field draws. A cell whose corners alternate (a saddle) is settled by its middle, as the bilinear
 * field settles it. Land (> 0) lies on the right of each ring as it runs (in the image, y down): outer coasts run
 * clockwise on screen, and the shores of lakes and seas inside the land counter-clockwise. x is unwrapped along a
 * ring, so a ring crossing the seam runs past 0 or `width`.
 */
export function contours(value: (x: number, y: number) => number, width: number, height: number, sub: number): Ring[] {
  const at = (x: number, y: number) => (y < 0 || y >= height ? -1 : value(((x % width) + width) % width, y));
  const columns = width * sub;
  // A crossing's key: which edge of the fine grid it's on (h: along a row, v: along a column) and where; its point.
  const edgeKey = (X: number, Y: number, vertical: boolean) => (Y * columns + (((X % columns) + columns) % columns)) * 2 + (vertical ? 1 : 0);
  const next = new Map<number, number>();
  const point = new Map<number, [number, number]>();
  const v = new Float64Array((sub + 1) * (sub + 1));
  type Crossing = { key: number; leaving: boolean };
  const found: Crossing[] = [];
  for (let y = -1; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const a = at(x, y), b = at(x + 1, y), c = at(x, y + 1), d = at(x + 1, y + 1);
      const land = (a > 0 ? 1 : 0) + (b > 0 ? 1 : 0) + (c > 0 ? 1 : 0) + (d > 0 ? 1 : 0);
      if (land === 0 || land === 4) continue;
      for (let j = 0; j <= sub; j++) {
        for (let i = 0; i <= sub; i++) {
          const [s, t] = [i / sub, j / sub];
          v[j * (sub + 1) + i] = (a * (1 - s) + b * s) * (1 - t) + (c * (1 - s) + d * s) * t;
        }
      }
      for (let j = 0; j < sub; j++) {
        for (let i = 0; i < sub; i++) {
          // The fine cell's corners clockwise on screen from the top left, and its edges between them.
          const X = x * sub + i;
          const Y = (y + 1) * sub + j;
          const corners = [v[j * (sub + 1) + i]!, v[j * (sub + 1) + i + 1]!, v[(j + 1) * (sub + 1) + i + 1]!, v[(j + 1) * (sub + 1) + i]!];
          const fine = corners.reduce((n, q) => n + (q > 0 ? 1 : 0), 0);
          if (fine === 0 || fine === 4) continue;
          const spots: [number, number][] = [[X, Y], [X + 1, Y], [X + 1, Y + 1], [X, Y + 1]];
          const keys = [edgeKey(X, Y, false), edgeKey(X + 1, Y, true), edgeKey(X, Y + 1, false), edgeKey(X, Y, true)];
          found.length = 0;
          for (let k = 0; k < 4; k++) {
            const [p, q] = [corners[k]!, corners[(k + 1) % 4]!];
            if (p > 0 === q > 0) continue;
            const key = keys[k]!;
            if (!point.has(key)) {
              const f = p / (p - q);
              const [P, Q] = [spots[k]!, spots[(k + 1) % 4]!];
              // Fine-grid units to pixels: a pixel's center sits at its index + 0.5, and rows start at y = -1.
              point.set(key, [(P[0] + f * (Q[0] - P[0])) / sub + 0.5, (P[1] + f * (Q[1] - P[1])) / sub - 1 + 0.5]);
            }
            found.push({ key, leaving: p > 0 });
          }
          // Walking clockwise, the outline runs from where the walk leaves the land to where it comes back: with the
          // middle on land each leaving pairs with the next coming back (the sea corners are cut off), else with the
          // one before (the land corners are).
          const middle = corners[0]! + corners[1]! + corners[2]! + corners[3]! > 0;
          for (let k = 0; k < found.length; k++) {
            if (!found[k]!.leaving) continue;
            const partner = found[(k + (middle || found.length === 2 ? 1 : found.length - 1)) % found.length]!;
            next.set(found[k]!.key, partner.key);
          }
        }
      }
    }
  }
  const rings: Ring[] = [];
  for (const start of next.keys()) {
    if (!point.has(start)) continue;
    const ring: Ring = [];
    let key: number | undefined = start;
    let shift = 0;
    while (key !== undefined && point.has(key)) {
      const [px, py] = point.get(key)!;
      point.delete(key);
      if (ring.length) {
        const last = ring[ring.length - 1]!;
        if (px + shift - last[0] > width / 2) shift -= width;
        else if (last[0] - (px + shift) > width / 2) shift += width;
      }
      ring.push([px + shift, py]);
      key = next.get(key);
    }
    rings.push(ring);
  }
  return rings;
}

/**
 * Like `contours`, but evaluates an arbitrary continuous signed field `evalAt(mx, my)` (in map pixels, positive on
 * land) directly on each cell of a `width x height` grid (`scale` grid cells per map pixel) cut `sub` times either way.
 * `skipCell(cx, cy)` may return true when the cell (corners (cx,cy)..(cx+1,cy+1)) cannot cross 0.
 */
export function contoursField(
  evalAt: (mx: number, my: number) => number,
  skipCell: (cx: number, cy: number) => boolean,
  width: number,
  height: number,
  sub: number,
  scale: number,
): Ring[] {
  const mapWidth = width / scale;
  const mapHeight = height / scale;
  const columns = width * sub;
  const edgeKey = (X: number, Y: number, vertical: boolean) => (Y * columns + (((X % columns) + columns) % columns)) * 2 + (vertical ? 1 : 0);
  const next = new Map<number, number>();
  const point = new Map<number, [number, number]>();
  const v = new Float64Array((sub + 1) * (sub + 1));
  type Crossing = { key: number; leaving: boolean };
  const found: Crossing[] = [];
  for (let cy = -1; cy < height; cy++) {
    for (let cx = 0; cx < width; cx++) {
      if (cy >= 0 && cy < height - 1 && skipCell(cx, cy)) continue;
      let anyPos = false;
      let anyNeg = false;
      for (let j = 0; j <= sub; j++) {
        const my = (cy + j / sub + 0.5) / scale;
        const outsideY = my < 0.5 / scale || my > mapHeight - 0.5 / scale;
        for (let i = 0; i <= sub; i++) {
          const mx = (cx + i / sub + 0.5) / scale;
          const val = outsideY ? -1 : evalAt(mx, my);
          v[j * (sub + 1) + i] = val;
          if (val > 0) anyPos = true;
          else anyNeg = true;
        }
      }
      if (!anyPos || !anyNeg) continue;
      for (let j = 0; j < sub; j++) {
        for (let i = 0; i < sub; i++) {
          const X = cx * sub + i;
          const Y = (cy + 1) * sub + j;
          const corners = [v[j * (sub + 1) + i]!, v[j * (sub + 1) + i + 1]!, v[(j + 1) * (sub + 1) + i + 1]!, v[(j + 1) * (sub + 1) + i]!];
          const fine = (corners[0]! > 0 ? 1 : 0) + (corners[1]! > 0 ? 1 : 0) + (corners[2]! > 0 ? 1 : 0) + (corners[3]! > 0 ? 1 : 0);
          if (fine === 0 || fine === 4) continue;
          const spots: [number, number][] = [[X, Y], [X + 1, Y], [X + 1, Y + 1], [X, Y + 1]];
          const keys = [edgeKey(X, Y, false), edgeKey(X + 1, Y, true), edgeKey(X, Y + 1, false), edgeKey(X, Y, true)];
          found.length = 0;
          for (let k = 0; k < 4; k++) {
            const [p, q] = [corners[k]!, corners[(k + 1) % 4]!];
            if (p > 0 === q > 0) continue;
            const key = keys[k]!;
            if (!point.has(key)) {
              const f = p / (p - q);
              const [P, Q] = [spots[k]!, spots[(k + 1) % 4]!];
              point.set(key, [((P[0] + f * (Q[0] - P[0])) / sub + 0.5) / scale, ((P[1] + f * (Q[1] - P[1])) / sub - 1 + 0.5) / scale]);
            }
            found.push({ key, leaving: p > 0 });
          }
          const middle = corners[0]! + corners[1]! + corners[2]! + corners[3]! > 0;
          for (let k = 0; k < found.length; k++) {
            if (!found[k]!.leaving) continue;
            const partner = found[(k + (middle || found.length === 2 ? 1 : found.length - 1)) % found.length]!;
            next.set(found[k]!.key, partner.key);
          }
        }
      }
    }
  }
  const rings: Ring[] = [];
  for (const start of next.keys()) {
    if (!point.has(start)) continue;
    const ring: Ring = [];
    let key: number | undefined = start;
    let shift = 0;
    while (key !== undefined && point.has(key)) {
      const [px, py] = point.get(key)!;
      point.delete(key);
      if (ring.length) {
        const last = ring[ring.length - 1]!;
        if (px + shift - last[0] > mapWidth / 2) shift -= mapWidth;
        else if (last[0] - (px + shift) > mapWidth / 2) shift += mapWidth;
      }
      ring.push([px + shift, py]);
      key = next.get(key);
    }
    rings.push(ring);
  }
  return rings;
}

/** Twice a ring's signed area: positive for a ring running clockwise on screen (y down). */
export function area2(ring: Ring): number {
  let sum = 0;
  for (let i = 0; i < ring.length; i++) {
    const [x0, y0] = ring[i]!;
    const [x1, y1] = ring[(i + 1) % ring.length]!;
    sum += x0 * y1 - x1 * y0;
  }
  return sum;
}

/** A closed ring simplified (Douglas–Peucker) to within `tolerance` pixels, keeping its two farthest-apart points. */
export function simplifyRing(ring: Ring, tolerance: number): Ring {
  if (ring.length < 4) return ring;
  // Split at the first point and the point farthest from it, and simplify each half as a line.
  let far = 0;
  let best = -1;
  for (let i = 1; i < ring.length; i++) {
    const d = (ring[i]![0] - ring[0]![0]) ** 2 + (ring[i]![1] - ring[0]![1]) ** 2;
    if (d > best) [best, far] = [d, i];
  }
  const keep = new Uint8Array(ring.length + 1);
  keep[0] = keep[far] = keep[ring.length] = 1;
  const pointAt = (i: number) => ring[i % ring.length]!;
  const stack: [number, number][] = [[0, far], [far, ring.length]];
  while (stack.length) {
    const [from, to] = stack.pop()!;
    const [ax, ay] = pointAt(from);
    const [bx, by] = pointAt(to);
    const [dx, dy] = [bx - ax, by - ay];
    const length = Math.hypot(dx, dy);
    let worst = -1;
    let index = -1;
    for (let i = from + 1; i < to; i++) {
      const [px, py] = pointAt(i);
      const d = length > 0 ? Math.abs((px - ax) * dy - (py - ay) * dx) / length : Math.hypot(px - ax, py - ay);
      if (d > worst) [worst, index] = [d, i];
    }
    if (worst > tolerance) {
      keep[index] = 1;
      stack.push([from, index], [index, to]);
    }
  }
  return ring.filter((_, i) => keep[i]);
}

/** Whether a point lies inside a ring (even-odd). */
export function inside([x, y]: [number, number], ring: Ring): boolean {
  let within = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i]!;
    const [xj, yj] = ring[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) within = !within;
  }
  return within;
}

/**
 * The land as polygons, each its outer ring and the shores inside it, from contours' rings: rings running clockwise
 * are outer coasts, the rest the shores of what lies within the smallest outer ring around them.
 */
export function landPolygons(rings: Ring[]): Ring[][] {
  const outer: { ring: Ring; area: number; box: [number, number, number, number] }[] = [];
  const holes: Ring[] = [];
  const box = (r: Ring): [number, number, number, number] => {
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of r) [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
    return [x0, y0, x1, y1];
  };
  for (const r of rings) {
    if (r.length < 3) continue;
    const a = area2(r);
    if (a > 0) outer.push({ ring: r, area: a, box: box(r) });
    else if (a < 0) holes.push(r);
  }
  outer.sort((p, q) => p.area - q.area);
  const polygons = outer.map((o) => [o.ring]);
  for (const h of holes) {
    const [x0, y0, x1, y1] = box(h);
    const k = outer.findIndex((o) => o.box[0] <= x0 && o.box[1] <= y0 && o.box[2] >= x1 && o.box[3] >= y1 && inside(h[0]!, o.ring));
    if (k >= 0) polygons[k]!.push(h);
  }
  return polygons;
}
