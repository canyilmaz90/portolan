// The map Godot draws: the built counties of 1490 (build/map, from build.ts) as shapes to draw, a county-id image to
// pick with, and a table of counties and holders.
//
//   npm run map:export [-- --preview <png>]
//
// Reads build/map/world-{lo,mid,hi,max}.topo.json and meta.json, and the 1490 content (data/content/), and writes
// godot/data/map/: shapes_<level>.bin.zst, county_ids.rg8.zst, coast.r8.zst and counties.json; for the terrain's
// export (scripts/terrain/export.ts), build/map/lake_ids.r16.zst; and for the sim, data/content/links.json: which
// counties an army can march between, by land or across a strait.
//
// Everything is in the image's pixels: Miller cylindrical, east-west wrapping, 84°N to about 57.8°S, WIDTH x HEIGHT.
// County n is counties[n - 1] in the table, the counties sorted by id as the sim numbers them; 0 is water.
//
// The image: row-major from the top, two bytes per pixel (low byte, high byte) of a county number. The lakes' image
// is the same with a lake's number (its place among the shapes file's lakes, from 1).
//
// The coast: one byte per pixel, 128 + COAST_STEPS x the signed distance in pixels from the pixel's center to the
// nearest shore of the sea or a lake (positive on land), clamped to 0..255.
//
// A shapes file (one per detail level, read by crates/mapmesh): little-endian i32s throughout.
//   "PSH1", points per pixel, county count, lake count, arc count;
//   each arc: its point count, then x, y of its first point and the deltas to each next one;
//   each county, then each lake: its polygon count; per polygon its ring count (the outer ring first, then holes);
//   per ring its arc count and the arcs (~i for arc i reversed).
//
// The rivers file, rivers.bin.zst (read by crates/mapmesh): little-endian i32s too. "RIV1", points per pixel, line
// count; each line: Natural Earth's stroke weight in thousandths (about 150 to 2000, growing downstream), its point
// count, then x, y of its first point and the deltas to each next one. A line never crosses the map's east-west seam.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { constants, crc32, deflateSync, zstdCompressSync } from "node:zlib";
import mapshaper from "mapshaper";
import { loadContent } from "../content/load.ts";
import { CoastGrid } from "./coast.ts";
import { contoursField, landPolygons, type Ring as PixelRing, simplifyRing } from "./conform.ts";
import { DETAIL_LEVELS, FINEST_SCALE } from "./detail.ts";
import { haversineKm } from "./lib.ts";
import { ADJACENCY_OVERRIDES, CONTENT_DIR, OUT_DIR, OUT_META, OUT_TOPO, ROOT } from "./paths.ts";
import { WORLD_WIDTH } from "./projection.ts";

const WIDTH = 8192;
const HEIGHT = 4096;
const LAT_TOP = 84;
/** The shapes files' grid: points per pixel. */
const POINTS_PER_PIXEL = 256;
/** Stateless land in the preview, as on the map. */
const STATELESS = [214, 211, 204];
const WATER = [38, 62, 88];

type Ring = [number, number][];
type Topology = {
  /** In lon/lat (written without quantization). */
  arcs: [number, number][][];
  objects: Record<string, { geometries: { type: string; arcs: number[][] | number[][][]; properties: { id: string } }[] }>;
};

const args = process.argv.slice(2);
const preview = args.includes("--preview") ? args[args.indexOf("--preview") + 1] : undefined;
const outDir = join(ROOT, "godot/data/map");

// --- Projection ------------------------------------------------------------------------------------------------

const RAD = Math.PI / 180;
const miller = (lat: number): number => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * RAD));
/** Pixels per radian of longitude; the image spans 2π across, so π * HEIGHT / WIDTH down. */
const SCALE = WIDTH / (2 * Math.PI);
const Y_TOP = miller(LAT_TOP);
const latBottom = Math.atan(Math.exp((Y_TOP - Math.PI * (HEIGHT / WIDTH) * 2) / 1.25)) / (0.4 * RAD) - 45 / 0.4;
const project = ([lon, lat]: [number, number]): [number, number] => [
  (lon + 180) * RAD * SCALE,
  (Y_TOP - miller(Math.max(-89, Math.min(89, lat)))) * SCALE,
];

// --- TopoJSON --------------------------------------------------------------------------------------------------

type Geometry = Topology["objects"][string]["geometries"][number];
const LEVELS = ["lo", "mid", "hi", "max"] as const;

/**
 * A detail level's counties and lakes, repaired: learn-cc rounded its coordinates after simplifying, which left
 * some rings crossing themselves (and their triangles spilling out); mapshaper's -clean repairs them and keeps shared
 * arcs shared. gap-fill-area=0 keeps it from filling real gaps. A county too small for the level can vanish.
 */
async function loadTopology(level: (typeof LEVELS)[number]): Promise<{ topo: Topology; arcs: [number, number][][] }> {
  const out = await mapshaper.applyCommands(
    "-i in.json -clean gap-fill-area=0 target=subregions -clean gap-fill-area=0 target=lakes " +
      "-o format=topojson no-quantization target=subregions,lakes out.json",
    { "in.json": readFileSync(OUT_TOPO(level), "utf8") },
  );
  const topo = JSON.parse(String(out["out.json"])) as Topology;
  return { topo, arcs: topo.arcs };
}
/** A geometry's polygons, each a list of rings given as arc references. */
const polygonsOf = (g: Geometry): number[][][] => (g.type === "Polygon" ? [g.arcs as number[][]] : (g.arcs as number[][][]));

const { topo, arcs } = await loadTopology("max");
const ring = (indices: number[]): Ring => {
  const out: Ring = [];
  for (const i of indices) {
    const arc = i < 0 ? arcs[~i]!.slice().reverse() : arcs[i]!;
    // Consecutive arcs share their joining point.
    out.push(...(out.length ? arc.slice(1) : arc));
  }
  return out;
};
const rings = (g: Geometry): Ring[] => polygonsOf(g).flatMap((p) => p.map(ring));

// --- Rasterizing -----------------------------------------------------------------------------------------------

const ids = new Uint16Array(WIDTH * HEIGHT);

/** Paints every pixel whose center lies inside `shape` (even-odd over all its rings) with `value`; returns the count. */
function fill(
  shape: Ring[],
  value: number,
  target: Uint16Array | Uint8Array = ids,
  w = WIDTH,
  h = HEIGHT,
  scale = 1,
): number {
  const crossings = new Map<number, number[]>();
  for (const r of shape) {
    const pts = r.map((p) => {
      const [px, py] = project(p);
      return [px * scale, py * scale] as [number, number];
    });
    for (let i = 0; i < pts.length - 1; i++) {
      const [x0, y0] = pts[i]!;
      const [x1, y1] = pts[i + 1]!;
      if (y0 === y1) continue;
      // Rows whose center line y + 0.5 lies in [min, max).
      const top = Math.max(0, Math.ceil(Math.min(y0, y1) - 0.5));
      const bottom = Math.min(h - 1, Math.ceil(Math.max(y0, y1) - 0.5) - 1);
      for (let row = top; row <= bottom; row++) {
        const x = x0 + ((row + 0.5 - y0) * (x1 - x0)) / (y1 - y0);
        let list = crossings.get(row);
        if (!list) crossings.set(row, (list = []));
        list.push(x);
      }
    }
  }
  let painted = 0;
  for (const [row, xs] of crossings) {
    xs.sort((a, b) => a - b);
    for (let i = 0; i + 1 < xs.length; i += 2) {
      const from = Math.max(0, Math.ceil(xs[i]! - 0.5));
      const to = Math.min(w, Math.ceil(xs[i + 1]! - 0.5));
      if (to > from) target.fill(value, row * w + from, row * w + to);
      painted += Math.max(0, to - from);
    }
  }
  return painted;
}

// --- Content ---------------------------------------------------------------------------------------------------

type Meta = { subregions: { id: string; name: string; region: string; label: [number, number]; neighbors: string[] }[] };
const meta = JSON.parse(readFileSync(OUT_META, "utf8")) as Meta;
const content = loadContent();
const nations = content.nationIds.map((id) => content.nations[id]!);
const nationIndex = new Map(nations.map((n, i) => [n.id, i]));
const holderOfCounty = new Map(content.countyIds.map((c) => [c, content.provinces[content.counties[c]!.province]!.holder]));

// Counties sorted by id, so the numbering doesn't depend on file order.
const counties = meta.subregions.slice().sort((a, b) => (a.id < b.id ? -1 : 1));
const shapes = new Map(topo.objects.subregions!.geometries.map((g) => [g.properties.id, rings(g)]));

const t0 = performance.now();
counties.forEach((c, i) => fill(shapes.get(c.id) ?? [], i + 1));
let lakePixels = 0;
for (const g of topo.objects.lakes!.geometries) lakePixels += fill(rings(g), 0);

// Every county keeps at least its label pixel, however small or drowned.
const pixels = new Uint32Array(counties.length + 1);
for (const v of ids) pixels[v]!++;
const forced: string[] = [];
counties.forEach((c, i) => {
  if (pixels[i + 1]! > 0) return;
  const [x, y] = project(c.label).map(Math.floor) as [number, number];
  ids[Math.min(HEIGHT - 1, y) * WIDTH + (x % WIDTH)] = i + 1;
  pixels[i + 1] = 1;
  forced.push(c.id);
});
const rasterMs = performance.now() - t0;

// --- The coast -------------------------------------------------------------------------------------------------

/** Coast grid detail relative to the map (2 = 16384 x 8192, matching terrain:export's DETAIL=2), steps per map pixel,
 * and the distance it reaches either side of the shore (map pixels). */
const COAST_DETAIL = 2;
const COAST_W = WIDTH * COAST_DETAIL;
const COAST_H = HEIGHT * COAST_DETAIL;
const COAST_STEPS = 12;
const COAST_REACH = 128 / COAST_STEPS;

// Fine land mask and lake ids rasterized directly from the vector polygons on COAST_W x COAST_H,
// so narrow straits, small islands and small lakes (like Bientina, Bolsena, Como's arms) stay crisp and never
// collapse to coarse 8192 x 4096 nearest-neighbour pixels.
const fineLand = new Uint8Array(COAST_W * COAST_H);
counties.forEach((c) => fill(shapes.get(c.id) ?? [], 1, fineLand, COAST_W, COAST_H, COAST_DETAIL));
const lakeIds = new Uint16Array(COAST_W * COAST_H);
topo.objects.lakes!.geometries.forEach((g, i) => {
  const r = rings(g);
  fill(r, 0, fineLand, COAST_W, COAST_H, COAST_DETAIL);
  fill(r, i + 1, lakeIds, COAST_W, COAST_H, COAST_DETAIL);
});

/**
 * Signed distance to the nearest shore in map pixels (positive on land) on the COAST_W x COAST_H grid: exact within
 * a fine pixel and a half of the shore from the vector shore segments, and carried outward up to COAST_REACH in two
 * passes over the grid. Shores are the outer coasts of the dissolved landmass (so internal county borders with tiny
 * topological gaps are never treated as shores) and the lakes' arcs.
 */
async function coastField(): Promise<Uint8Array> {
  const dissolved = await mapshaper.applyCommands(
    "-i in.json -dissolve2 target=subregions -o format=topojson no-quantization target=subregions out.json",
    { "in.json": readFileSync(OUT_TOPO("max"), "utf8") },
  );
  const landTopo = JSON.parse(String(dissolved["out.json"])) as Topology;
  const shoreArcs: [number, number][][] = [...landTopo.arcs];
  const lakeArcs = new Set<number>();
  for (const g of topo.objects.lakes!.geometries) for (const i of polygonsOf(g).flat(2)) lakeArcs.add(i < 0 ? ~i : i);
  for (const arc of lakeArcs) shoreArcs.push(arcs[arc]!);

  // Squared distance (in fine cells) to the nearest shore point found so far, and that point relative to cell center.
  const maxCell = Math.ceil(COAST_REACH * COAST_DETAIL) + 1;
  const maxD2 = maxCell * maxCell;
  const d2 = new Float32Array(COAST_W * COAST_H).fill(Infinity);
  const ox = new Float32Array(COAST_W * COAST_H);
  const oy = new Float32Array(COAST_W * COAST_H);
  for (const rawArc of shoreArcs) {
    const pts = rawArc.map((p) => {
      const [px, py] = project(p);
      return [px * COAST_DETAIL, py * COAST_DETAIL] as [number, number];
    });
    if (pts.every((p) => p[0] <= 0) || pts.every((p) => p[0] >= COAST_W)) continue;
    for (let k = 0; k + 1 < pts.length; k++) {
      const [x0, y0] = pts[k]!;
      const [x1, y1] = pts[k + 1]!;
      const [dx, dy] = [x1 - x0, y1 - y0];
      const length2 = dx * dx + dy * dy;
      const yMin = Math.max(0, Math.floor(Math.min(y0, y1) - 1.5));
      const yMax = Math.min(COAST_H - 1, Math.floor(Math.max(y0, y1) + 1.5));
      const xMin = Math.floor(Math.min(x0, x1) - 1.5);
      const xMax = Math.floor(Math.max(x0, x1) + 1.5);
      for (let y = yMin; y <= yMax; y++) {
        const cy = y + 0.5;
        const row = y * COAST_W;
        for (let x = xMin; x <= xMax; x++) {
          const cx = x + 0.5;
          const t = length2 > 0 ? Math.max(0, Math.min(1, ((cx - x0) * dx + (cy - y0) * dy) / length2)) : 0;
          const qx = x0 + t * dx - cx;
          const qy = y0 + t * dy - cy;
          const dist2 = qx * qx + qy * qy;
          const i = row + (((x % COAST_W) + COAST_W) % COAST_W);
          if (dist2 < d2[i]!) {
            d2[i] = dist2;
            ox[i] = qx;
            oy[i] = qy;
          }
        }
      }
    }
  }
  const pass = (neighbors: [number, number][], forward: boolean) => {
    for (let n = 0; n < COAST_H; n++) {
      const y = forward ? n : COAST_H - 1 - n;
      const row = y * COAST_W;
      for (let m = 0; m < COAST_W; m++) {
        const x = forward ? m : COAST_W - 1 - m;
        const i = row + x;
        let best = d2[i]!;
        let bx = ox[i]!;
        let by = oy[i]!;
        let updated = false;
        for (const [nx, ny] of neighbors) {
          const py = y + ny;
          if (py < 0 || py >= COAST_H) continue;
          const j = py * COAST_W + ((x + nx + COAST_W) % COAST_W);
          if (d2[j]! >= maxD2) continue;
          const qx = ox[j]! + nx;
          const qy = oy[j]! + ny;
          const dist2 = qx * qx + qy * qy;
          if (dist2 < best) {
            best = dist2;
            bx = qx;
            by = qy;
            updated = true;
          }
        }
        if (updated) {
          d2[i] = best;
          ox[i] = bx;
          oy[i] = by;
        }
      }
    }
  };
  pass([[-1, -1], [0, -1], [1, -1], [-1, 0]], true);
  pass([[1, 1], [0, 1], [-1, 1], [1, 0]], false);
  const out = new Uint8Array(COAST_W * COAST_H);
  for (let i = 0; i < out.length; i++) {
    const dist = Math.min(COAST_REACH, Math.sqrt(d2[i]!) / COAST_DETAIL);
    const signed = fineLand[i] !== 0 ? dist : -dist;
    out[i] = Math.max(0, Math.min(255, Math.round(128 + COAST_STEPS * signed)));
  }
  return out;
}

const t1 = performance.now();
const coast = await coastField();
const coastGrid = new CoastGrid(coast, COAST_W, COAST_H, WIDTH, HEIGHT, 128, COAST_STEPS);
const coastMs = performance.now() - t1;

// --- The counties cut to the coast ------------------------------------------------------------------------------

/**
 * The terrain draws the shore where the smooth coast field (Catmull-Rom + coastal wandering on COAST_W x COAST_H)
 * crosses 0; up close a pixel spans a hundred screen pixels, so the counties are cut to the smooth field's outlines
 * (conform.ts), traced on a grid OUTLINE_SUB times finer than the coast grid and simplified to OUTLINE_TOLERANCE
 * map pixels, and land the field has that no county covers goes to the county nearest it. Borders, fills, rivers,
 * towns and the terrain then share one coast in every mode.
 */
const OUTLINE_SUB = 3;
const OUTLINE_TOLERANCE = 0.02;
const unproject = ([x, y]: [number, number]): [number, number] => [
  x / SCALE / RAD - 180,
  (Math.atan(Math.exp((Y_TOP - y / SCALE) / 1.25)) - Math.PI / 4) / 0.4 / RAD,
];
type Polygonal = { type: "Polygon"; coordinates: [number, number][][] } | { type: "MultiPolygon"; coordinates: [number, number][][][] };
type Features = { type: "FeatureCollection"; features: { type: "Feature"; properties: Record<string, unknown>; geometry: Polygonal | null }[] };

async function conformCounties(): Promise<{ text: string; outlines: number; leftovers: number; dropped: number; lost: string[] }> {
  // Skip cells whose four corners are all strictly > 0.75 map px on the same side of the shore:
  // Catmull-Rom + wander shifts the zero crossing by less than 0.25 map px, so such cells never cross 0.
  const hiCut = Math.min(255, Math.ceil(128 + COAST_STEPS * 0.75));
  const loCut = Math.max(0, Math.floor(128 - COAST_STEPS * 0.75));
  const skipCell = (cx: number, cy: number): boolean => {
    const cx1 = (cx + 1) % COAST_W;
    const r0 = cy * COAST_W;
    const r1 = (cy + 1) * COAST_W;
    const a = coast[r0 + cx]!;
    const b = coast[r0 + cx1]!;
    const c = coast[r1 + cx]!;
    const d = coast[r1 + cx1]!;
    return (a > hiCut && b > hiCut && c > hiCut && d > hiCut) || (a < loCut && b < loCut && c < loCut && d < loCut);
  };
  const outlines = contoursField(
    (mx, my) => coastGrid.signed(mx, my),
    skipCell,
    COAST_W,
    COAST_H,
    OUTLINE_SUB,
    COAST_DETAIL,
  ).map((r) => simplifyRing(r, OUTLINE_TOLERANCE));
  const polygons = landPolygons(outlines);
  // A polygon running past the seam also goes in a copy a map's width over, to cut the counties on the other side.
  const shifted = polygons.flatMap((p) => {
    let minX = Infinity;
    let maxX = -Infinity;
    for (const q of p[0]!) {
      if (q[0] < minX) minX = q[0];
      if (q[0] > maxX) maxX = q[0];
    }
    return [0, ...(minX < 0 ? [WIDTH] : []), ...(maxX > WIDTH ? [-WIDTH] : [])].map((dx) =>
      p.map((r) => r.map(([x, y]): [number, number] => [x + dx, y])),
    );
  });
  const closed = (r: PixelRing) => [...r, r[0]!].map(unproject);
  const land: Features = {
    type: "FeatureCollection",
    features: shifted.map((p) => ({ type: "Feature", properties: {}, geometry: { type: "Polygon", coordinates: p.map(closed) } })),
  };
  const cut = await mapshaper.applyCommands(
    "-i in.json land.json combine-files -clean gap-fill-area=0 target=subregions " +
      "-clip land target=subregions + name=clipped -erase subregions target=land + name=leftover " +
      "-clip bbox=-180,-90,180,90 target=leftover -explode target=leftover " +
      "-o format=geojson target=clipped clipped.json -o format=geojson geojson-type=FeatureCollection target=leftover leftover.json",
    { "in.json": readFileSync(OUT_TOPO("max"), "utf8"), "land.json": land },
  );
  const clipped = JSON.parse(String(cut["clipped.json"])) as Features;
  const leftover = JSON.parse(String(cut["leftover.json"])) as Features;
  // Each piece of land no county covered goes to the county most pixels around its edge belong to.
  let dropped = 0;
  const pieces = leftover.features.flatMap((f) => {
    if (!f.geometry) return [];
    const rings = (f.geometry.type === "Polygon" ? [f.geometry.coordinates] : f.geometry.coordinates).flat();
    const votes = new Map<number, number>();
    for (const r of rings) {
      for (const lonLat of r) {
        const [x, y] = project(lonLat);
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const py = Math.floor(y - 0.5 + dy);
            if (py < 0 || py >= HEIGHT) continue;
            const v = ids[py * WIDTH + ((Math.floor(x - 0.5 + dx) % WIDTH) + WIDTH) % WIDTH]!;
            if (v) votes.set(v, (votes.get(v) ?? 0) + 1);
          }
        }
      }
    }
    const best = [...votes].sort((a, b) => b[1] - a[1] || a[0] - b[0])[0];
    if (!best) {
      dropped++;
      return [];
    }
    return [{ ...f, properties: { id: counties[best[0] - 1]!.id } }];
  });
  const joined = await mapshaper.applyCommands(
    "-i clipped.json pieces.json combine-files -merge-layers target=clipped,pieces name=subregions force " +
      "-dissolve2 id -clean gap-fill-area=0 -o format=topojson no-quantization target=subregions out.json",
    { "clipped.json": clipped, "pieces.json": { type: "FeatureCollection", features: pieces } },
  );
  const text = String(joined["out.json"]);
  const kept = new Set((JSON.parse(text) as Topology).objects.subregions!.geometries.map((g) => g.properties.id));
  return { text, outlines: outlines.length, leftovers: pieces.length, dropped, lost: counties.filter((c) => !kept.has(c.id)).map((c) => c.id) };
}

/**
 * The cut counties at each detail level: the finest as cut, the others simplified from it to about a pixel where
 * the next level takes over (as build.ts simplifies its levels). In the image's own pixels, snapped to the shapes
 * files' grid before they're cleaned: simplifying elsewhere left thin spikes that crossed themselves once snapped.
 */
async function conformedLevels(max: string): Promise<Record<(typeof LEVELS)[number], Topology>> {
  const snap = (v: number) => Math.round(v * POINTS_PER_PIXEL) / POINTS_PER_PIXEL;
  const toPixels = (p: [number, number]): [number, number] => project(p).map(snap) as [number, number];
  const mapArcs = (text: string, f: (p: [number, number]) => [number, number]): string => {
    const topo = JSON.parse(text) as Topology;
    topo.arcs = topo.arcs.map((arc) => arc.map(f));
    return JSON.stringify(topo);
  };
  const intervalFor = (level: number) => WIDTH / 360 / ((DETAIL_LEVELS[level + 1]?.from ?? FINEST_SCALE) * (WORLD_WIDTH / 360));
  const out: Partial<Record<(typeof LEVELS)[number], Topology>> = { max: JSON.parse(max) as Topology };
  let source = mapArcs(max, toPixels);
  for (let level = DETAIL_LEVELS.length - 2; level >= 0; level--) {
    const simplified = await mapshaper.applyCommands(
      `-i in.json -simplify planar interval=${intervalFor(level)} keep-shapes -o format=topojson no-quantization out.json`,
      { "in.json": source },
    );
    source = mapArcs(String(simplified["out.json"]), ([x, y]) => [snap(x), snap(y)]);
    const cleaned = await mapshaper.applyCommands(
      "-i in.json -clean gap-fill-area=0 target=subregions -o format=topojson no-quantization target=subregions out.json",
      { "in.json": source },
    );
    out[DETAIL_LEVELS[level]!.name] = JSON.parse(mapArcs(String(cleaned["out.json"]), unproject)) as Topology;
  }
  return out as Record<(typeof LEVELS)[number], Topology>;
}

const t2 = performance.now();
const conformed = await conformCounties();
const levels = await conformedLevels(conformed.text);
// The county image again, from the cut counties: its land is the field's.
{
  const cutTopo = levels.max;
  const cutArcs = cutTopo.arcs;
  const cutRing = (indices: number[]): Ring => {
    const out: Ring = [];
    for (const i of indices) {
      const arc = i < 0 ? cutArcs[~i]!.slice().reverse() : cutArcs[i]!;
      out.push(...(out.length ? arc.slice(1) : arc));
    }
    return out;
  };
  const cutShapes = new Map(cutTopo.objects.subregions!.geometries.map((g) => [g.properties.id, polygonsOf(g).flatMap((p) => p.map(cutRing))]));
  ids.fill(0);
  counties.forEach((c, i) => fill(cutShapes.get(c.id) ?? [], i + 1));
  pixels.fill(0);
  for (const v of ids) pixels[v]!++;
  counties.forEach((c, i) => {
    if (pixels[i + 1]! > 0) return;
    const [x, y] = project(c.label).map(Math.floor) as [number, number];
    ids[Math.min(HEIGHT - 1, y) * WIDTH + (x % WIDTH)] = i + 1;
    pixels[i + 1] = 1;
    if (!forced.includes(c.id)) forced.push(c.id);
  });
}
const conformMs = performance.now() - t2;
// Seats the cut left off their county's land: within a pixel of it is near enough for its houses (which stand on
// its land: settlements.gd).
const countyNumber = new Map(counties.map((c, i) => [c.id, i + 1]));
const offLand: string[] = [];
for (const id of content.countyIds) {
  const [x, y] = project(content.counties[id]!.seat).map(Math.floor) as [number, number];
  let near = false;
  for (let dy = -1; dy <= 1 && !near; dy++) {
    for (let dx = -1; dx <= 1 && !near; dx++) {
      const py = Math.min(HEIGHT - 1, Math.max(0, y + dy));
      near = ids[py * WIDTH + (((x + dx) % WIDTH) + WIDTH) % WIDTH] === countyNumber.get(id);
    }
  }
  if (!near) offLand.push(id);
}
let offCoast = 0;
for (let y = 0; y < HEIGHT; y++) {
  for (let x = 0; x < WIDTH; x++) {
    if ((ids[y * WIDTH + x] !== 0) !== (coastGrid.signed(x + 0.5, y + 0.5) > 0)) offCoast++;
  }
}
console.log(
  `coast: ${conformed.outlines} outlines; ${conformed.leftovers} pieces of land no county covered joined the nearest, ` +
    `${conformed.dropped} with none near dropped; ${offCoast} pixels whose county disagrees with the coast field; ` +
    `in ${(conformMs / 1000).toFixed(1)} s` + (conformed.lost.length ? `; counties with no land left: ${conformed.lost.join(", ")}` : "") +
    (offLand.length ? `; seats more than a pixel off their county's land: ${offLand.join(", ")}` : ""),
);

// --- Output ----------------------------------------------------------------------------------------------------

mkdirSync(outDir, { recursive: true });
const raw = Buffer.from(ids.buffer, ids.byteOffset, ids.byteLength);
const packed = zstdCompressSync(raw);
writeFileSync(join(outDir, "county_ids.rg8.zst"), packed);
const coastPacked = zstdCompressSync(coast, { params: { [constants.ZSTD_c_compressionLevel]: 19 } });
writeFileSync(join(outDir, "coast.r8.zst"), coastPacked);
writeFileSync(
  join(OUT_DIR, "lake_ids.r16.zst"),
  zstdCompressSync(Buffer.from(lakeIds.buffer), { params: { [constants.ZSTD_c_compressionLevel]: 19 } }),
);

const holderOf = (countyId: string): number | null => {
  const holder = holderOfCounty.get(countyId) ?? null;
  if (holder === null) return null;
  const i = nationIndex.get(holder);
  if (i === undefined) throw new Error(`county ${countyId}: unknown holder ${holder}`);
  return i;
};
const table = {
  format: 2,
  source: "the map and content of 1490",
  image: {
    file: "county_ids.rg8.zst",
    width: WIDTH,
    height: HEIGHT,
    projection: "miller",
    latTop: LAT_TOP,
    latBottom: Number(latBottom.toFixed(4)),
  },
  coast: { file: "coast.r8.zst", width: COAST_W, height: COAST_H, zero: 128, stepsPerPixel: COAST_STEPS },
  holders: nations.map((n) => ({
    id: n.id,
    name: n.name,
    color: n.color,
    overlord: n.overlord === undefined ? null : nationIndex.get(n.overlord) ?? null,
    playable: n.playable,
  })),
  counties: counties.map((c) => {
    const [x, y] = project(c.label);
    return { id: c.id, name: c.name, province: c.region, holder: holderOf(c.id), label: [Math.round(x), Math.round(y)] };
  }),
};
// --- Links -----------------------------------------------------------------------------------------------------

/**
 * The counties an army can march between: those sharing a land border (across 180° too), and those either side of a
 * strait in data/map/adjacency-overrides.json, found by its ends in the county image. Each pair once, a before b,
 * with the distance between their label points in km: [a, b, km] or [a, b, km, strait].
 */
function writeLinks(): number {
  const label = new Map(counties.map((c) => [c.id, c.label]));
  const links = new Map<string, [string, string, number, string?]>();
  const add = (a: string, b: string, strait?: string) => {
    if (a === b) return;
    const [x, y] = a < b ? [a, b] : [b, a];
    const km = Math.round(haversineKm(label.get(x)!, label.get(y)!));
    links.set(`${x} ${y}`, strait ? [x, y, km, strait] : [x, y, km]);
  };
  for (const c of counties) for (const n of c.neighbors) add(c.id, n);
  // The county at a strait's end, or the nearest within a few pixels (a narrow cape can fall between them).
  const countyAt = (lonLat: [number, number]): string | undefined => {
    const [x, y] = project(lonLat).map(Math.floor) as [number, number];
    let best: [number, number] | undefined;
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const v = ids[Math.min(HEIGHT - 1, Math.max(0, y + dy)) * WIDTH + (((x + dx) % WIDTH) + WIDTH) % WIDTH]!;
        const d = dx * dx + dy * dy;
        if (v > 0 && (!best || d < best[1])) best = [v, d];
      }
    }
    return best ? counties[best[0] - 1]!.id : undefined;
  };
  const straits = JSON.parse(readFileSync(ADJACENCY_OVERRIDES, "utf8")) as { name: string; a: [number, number]; b: [number, number] }[];
  for (const strait of straits) {
    const [a, b] = [countyAt(strait.a), countyAt(strait.b)];
    if (!a || !b) throw new Error(`strait "${strait.name}": its ${a ? "b" : "a"} end is not on a county`);
    add(a, b, strait.name);
  }
  const sorted = [...links.values()].sort((p, q) => (p[0] !== q[0] ? (p[0] < q[0] ? -1 : 1) : p[1] < q[1] ? -1 : 1));
  const body = sorted.map((l) => "    " + JSON.stringify(l)).join(",\n");
  const note = "Written by npm run map:export from the map's borders and data/map/adjacency-overrides.json; don't edit.";
  writeFileSync(join(CONTENT_DIR, "links.json"), `{\n  "note": ${JSON.stringify(note)},\n  "links": [\n${body}\n  ]\n}\n`);
  return sorted.length;
}

console.log(`links: ${writeLinks()} between counties`);

// --- Shapes ----------------------------------------------------------------------------------------------------


/** Writes a level's shapes file (format above); returns its size, its arc and point counts, and missing counties. */
function writeShapes(level: (typeof LEVELS)[number]) {
  // The cut counties: their coasts include the lakes' shores, so no lakes of their own.
  const topo = levels[level];
  const arcs = topo.arcs;
  const byId = new Map(topo.objects.subregions!.geometries.map((g) => [g.properties.id, g]));
  const missing = counties.filter((c) => !byId.has(c.id)).map((c) => c.id);
  const none: Geometry = { type: "MultiPolygon", arcs: [], properties: { id: "" } };
  const shapes = counties.map((c) => byId.get(c.id) ?? none);

  // Only the arcs the shapes use, renumbered in order of first use.
  const renumbered = new Map<number, number>();
  const used: number[] = [];
  const ref = (i: number): number => {
    const arc = i < 0 ? ~i : i;
    let j = renumbered.get(arc);
    if (j === undefined) {
      j = used.length;
      renumbered.set(arc, j);
      used.push(arc);
    }
    return i < 0 ? ~j : j;
  };
  const body: number[] = [];
  for (const g of shapes) {
    const polygons = polygonsOf(g);
    body.push(polygons.length);
    for (const p of polygons) {
      body.push(p.length);
      for (const r of p) {
        body.push(r.length);
        for (const i of r) body.push(ref(i));
      }
    }
  }

  // "PSH1" read as a little-endian i32.
  const out: number[] = [0x31485350, POINTS_PER_PIXEL, counties.length, shapes.length - counties.length, used.length];
  let points = 0;
  for (const a of used) {
    const pts = arcs[a]!.map(project);
    out.push(pts.length);
    points += pts.length;
    let [px, py] = [0, 0];
    for (const [x, y] of pts) {
      const [qx, qy] = [Math.round(x * POINTS_PER_PIXEL), Math.round(y * POINTS_PER_PIXEL)];
      out.push(qx - px, qy - py);
      [px, py] = [qx, qy];
    }
  }
  for (const v of body) out.push(v);
  const raw = Buffer.from(Int32Array.from(out).buffer);
  const packed = zstdCompressSync(raw);
  writeFileSync(join(outDir, `shapes_${level}.bin.zst`), packed);
  return { raw: raw.length, bytes: packed.length, arcs: used.length, points, missing };
}

const shapeFiles: Record<string, { file: string; bytes: number }> = {};
for (const level of LEVELS) {
  const { raw, bytes, arcs, points, missing } = writeShapes(level);
  shapeFiles[level] = { file: `shapes_${level}.bin.zst`, bytes: raw };
  console.log(
    `shapes_${level}: ${arcs} arcs, ${points} points, ${(bytes / 1e6).toFixed(1)} MB zstd` +
      (missing.length ? `; too small for the level: ${missing.join(", ")}` : ""),
  );
}
// --- Rivers ----------------------------------------------------------------------------------------------------

/** Writes the rivers file (format above) from the finest level's rivers; returns its size and counts. */
async function writeRivers() {
  const out = await mapshaper.applyCommands("-i in.json -o format=geojson target=rivers out.json", {
    "in.json": readFileSync(OUT_TOPO("max"), "utf8"),
  });
  type Line = [number, number][];
  const rivers = JSON.parse(String(out["out.json"])) as {
    features: { geometry: { type: "LineString"; coordinates: Line } | { type: "MultiLineString"; coordinates: Line[] } | null; properties: { w: number } }[];
  };
  // "RIV1" read as a little-endian i32.
  const words: number[] = [0x31564952, POINTS_PER_PIXEL, 0];
  let [lines, points] = [0, 0];
  const push = (pts: [number, number][], weight: number) => {
    if (pts.length < 2) return;
    words.push(Math.round(weight * 1000), pts.length);
    let [px, py] = [0, 0];
    for (const [x, y] of pts) {
      const [qx, qy] = [Math.round(x * POINTS_PER_PIXEL), Math.round(y * POINTS_PER_PIXEL)];
      words.push(qx - px, qy - py);
      [px, py] = [qx, qy];
    }
    lines++;
    points += pts.length;
  };
  for (const f of rivers.features) {
    if (!f.geometry) continue;
    const parts = f.geometry.type === "LineString" ? [f.geometry.coordinates] : f.geometry.coordinates;
    for (const part of parts) {
      // Split where a line jumps across the seam.
      let run: [number, number][] = [];
      for (const p of part.map(project)) {
        if (run.length && Math.abs(p[0] - run[run.length - 1]![0]) > WIDTH / 2) {
          push(run, f.properties.w);
          run = [];
        }
        run.push(p);
      }
      push(run, f.properties.w);
    }
  }
  words[2] = lines;
  const packed = zstdCompressSync(Buffer.from(Int32Array.from(words).buffer));
  writeFileSync(join(outDir, "rivers.bin.zst"), packed);
  return { raw: words.length * 4, bytes: packed.length, lines, points };
}

const rivers = await writeRivers();
console.log(`rivers: ${rivers.lines} lines, ${rivers.points} points, ${(rivers.bytes / 1e6).toFixed(1)} MB zstd`);
writeFileSync(join(outDir, "counties.json"), JSON.stringify({ ...table, shapes: shapeFiles, rivers: { file: "rivers.bin.zst", bytes: rivers.raw } }));

const sizes = Array.from(pixels.subarray(1)).sort((a, b) => a - b);
console.log(
  `${counties.length} counties, ${nations.length} holders, ${WIDTH}x${HEIGHT} (${latBottom.toFixed(1)}° to ${LAT_TOP}°) ` +
    `in ${(rasterMs / 1000).toFixed(1)} s; county_ids ${(packed.length / 1e6).toFixed(1)} MB zstd; ` +
    `coast in ${(coastMs / 1000).toFixed(1)} s, ${(coastPacked.length / 1e6).toFixed(1)} MB zstd`,
);
console.log(
  `pixels per county: min ${sizes[0]}, 1% ${sizes[Math.floor(sizes.length / 100)]}, median ${sizes[sizes.length >> 1]}; ` +
    `lakes ${lakePixels}; label pixel only: ${forced.length ? forced.join(", ") : "none"}`,
);

// --- Preview ---------------------------------------------------------------------------------------------------

if (preview) {
  const hex = (h: string): number[] => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const colors = table.counties.map((c) => (c.holder === null ? STATELESS : hex(nations[c.holder]!.color)));
  const step = 4;
  const w = WIDTH / step;
  const h = HEIGHT / step;
  const rows = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const v = ids[y * step * WIDTH + x * step]!;
      const rgb = v === 0 ? WATER : colors[v - 1]!;
      rows.set(rgb, y * (w * 3 + 1) + 1 + x * 3);
    }
  }
  writeFileSync(preview, png(w, h, rows));
  console.log(`preview ${preview}`);
}

/** An RGB PNG from filtered rows (a 0 filter byte before each). */
function png(w: number, h: number, rows: Buffer): Buffer {
  const chunk = (type: string, data: Buffer): Buffer => {
    const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(w, 0);
  header.writeUInt32BE(h, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
