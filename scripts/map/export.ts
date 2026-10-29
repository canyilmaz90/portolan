// The map Godot draws: the built counties of 1483 (build/map, from build.ts) as shapes to draw, a county-id image to
// pick with, and a table of counties and holders.
//
//   npm run map:export [-- --preview <png>]
//
// Reads build/map/world-{lo,mid,hi,max}.topo.json and meta.json, and the 1483 content (data/content/), and writes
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
import { crc32, deflateSync, zstdCompressSync } from "node:zlib";
import mapshaper from "mapshaper";
import { loadContent } from "../content/load.ts";
import { haversineKm } from "./lib.ts";
import { ADJACENCY_OVERRIDES, CONTENT_DIR, OUT_DIR, OUT_META, OUT_TOPO, ROOT } from "./paths.ts";

const WIDTH = 8192;
const HEIGHT = 4096;
const LAT_TOP = 84;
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
function fill(shape: Ring[], value: number, target = ids): number {
  const crossings = new Map<number, number[]>();
  for (const r of shape) {
    const pts = r.map(project);
    for (let i = 0; i < pts.length - 1; i++) {
      const [x0, y0] = pts[i]!;
      const [x1, y1] = pts[i + 1]!;
      if (y0 === y1) continue;
      // Rows whose center line y + 0.5 lies in [min, max).
      const top = Math.max(0, Math.ceil(Math.min(y0, y1) - 0.5));
      const bottom = Math.min(HEIGHT - 1, Math.ceil(Math.max(y0, y1) - 0.5) - 1);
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
      const to = Math.min(WIDTH, Math.ceil(xs[i + 1]! - 0.5));
      if (to > from) target.fill(value, row * WIDTH + from, row * WIDTH + to);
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

/** Pixels per step of the coast's distance, and the distance it reaches either side of the shore (pixels). */
const COAST_STEPS = 8;
const COAST_REACH = 16;

const lakeIds = new Uint16Array(WIDTH * HEIGHT);
topo.objects.lakes!.geometries.forEach((g, i) => fill(rings(g), i + 1, lakeIds));

/**
 * Each pixel's signed distance to the nearest shore (positive on land, as the county image has it): exact within a
 * pixel and a half of the shore, from the shore's own segments, and carried further by handing each pixel's nearest
 * shore point on to its neighbors in two passes over the image. Shores are the arcs only one county uses (the
 * antimeridian aside) and the lakes' arcs.
 */
function coastField(): Float32Array {
  const shore = new Set<number>();
  const uses = new Map<number, number>();
  for (const g of topo.objects.subregions!.geometries) {
    for (const i of polygonsOf(g).flat(2)) uses.set(i < 0 ? ~i : i, (uses.get(i < 0 ? ~i : i) ?? 0) + 1);
  }
  for (const [arc, n] of uses) if (n === 1) shore.add(arc);
  for (const g of topo.objects.lakes!.geometries) for (const i of polygonsOf(g).flat(2)) shore.add(i < 0 ? ~i : i);

  // Squared distance to the nearest shore point found so far, and that point relative to the pixel's center.
  const d2 = new Float32Array(WIDTH * HEIGHT).fill(Infinity);
  const ox = new Float32Array(WIDTH * HEIGHT);
  const oy = new Float32Array(WIDTH * HEIGHT);
  for (const arc of shore) {
    const pts = arcs[arc]!.map(project);
    if (pts.every((p) => p[0] <= 0) || pts.every((p) => p[0] >= WIDTH)) continue;
    for (let k = 0; k + 1 < pts.length; k++) {
      const [x0, y0] = pts[k]!;
      const [x1, y1] = pts[k + 1]!;
      const [dx, dy] = [x1 - x0, y1 - y0];
      const length2 = dx * dx + dy * dy;
      for (let y = Math.max(0, Math.floor(Math.min(y0, y1) - 1.5)); y <= Math.min(HEIGHT - 1, Math.floor(Math.max(y0, y1) + 1.5)); y++) {
        for (let x = Math.floor(Math.min(x0, x1) - 1.5); x <= Math.floor(Math.max(x0, x1) + 1.5); x++) {
          const [cx, cy] = [x + 0.5, y + 0.5];
          const t = length2 > 0 ? Math.max(0, Math.min(1, ((cx - x0) * dx + (cy - y0) * dy) / length2)) : 0;
          const [qx, qy] = [x0 + t * dx - cx, y0 + t * dy - cy];
          const i = y * WIDTH + ((x % WIDTH) + WIDTH) % WIDTH;
          if (qx * qx + qy * qy < d2[i]!) {
            d2[i] = qx * qx + qy * qy;
            ox[i] = qx;
            oy[i] = qy;
          }
        }
      }
    }
  }
  const pass = (neighbors: [number, number][], forward: boolean) => {
    for (let n = 0; n < HEIGHT; n++) {
      const y = forward ? n : HEIGHT - 1 - n;
      for (let m = 0; m < WIDTH; m++) {
        const x = forward ? m : WIDTH - 1 - m;
        const i = y * WIDTH + x;
        for (const [nx, ny] of neighbors) {
          if (y + ny < 0 || y + ny >= HEIGHT) continue;
          const j = (y + ny) * WIDTH + ((x + nx + WIDTH) % WIDTH);
          if (d2[j] === Infinity) continue;
          // The neighbor's nearest point, seen from this pixel.
          const [qx, qy] = [ox[j]! + nx, oy[j]! + ny];
          if (qx * qx + qy * qy < d2[i]!) {
            d2[i] = qx * qx + qy * qy;
            ox[i] = qx;
            oy[i] = qy;
          }
        }
      }
    }
  };
  pass([[-1, -1], [0, -1], [1, -1], [-1, 0]], true);
  pass([[1, 1], [0, 1], [-1, 1], [1, 0]], false);
  const out = new Float32Array(WIDTH * HEIGHT);
  for (let i = 0; i < out.length; i++) out[i] = (ids[i] !== 0 ? 1 : -1) * Math.min(COAST_REACH, Math.sqrt(d2[i]!));
  return out;
}

const t1 = performance.now();
const coastDistance = coastField();
const coast = new Uint8Array(WIDTH * HEIGHT);
for (let i = 0; i < coast.length; i++) coast[i] = Math.max(0, Math.min(255, Math.round(128 + COAST_STEPS * coastDistance[i]!)));
const coastMs = performance.now() - t1;

// --- Output ----------------------------------------------------------------------------------------------------

mkdirSync(outDir, { recursive: true });
const raw = Buffer.from(ids.buffer, ids.byteOffset, ids.byteLength);
const packed = zstdCompressSync(raw);
writeFileSync(join(outDir, "county_ids.rg8.zst"), packed);
const coastPacked = zstdCompressSync(coast);
writeFileSync(join(outDir, "coast.r8.zst"), coastPacked);
writeFileSync(join(OUT_DIR, "lake_ids.r16.zst"), zstdCompressSync(Buffer.from(lakeIds.buffer)));

const holderOf = (countyId: string): number | null => {
  const holder = holderOfCounty.get(countyId) ?? null;
  if (holder === null) return null;
  const i = nationIndex.get(holder);
  if (i === undefined) throw new Error(`county ${countyId}: unknown holder ${holder}`);
  return i;
};
const table = {
  format: 2,
  source: "the map and content of 1483",
  image: {
    file: "county_ids.rg8.zst",
    width: WIDTH,
    height: HEIGHT,
    projection: "miller",
    latTop: LAT_TOP,
    latBottom: Number(latBottom.toFixed(4)),
  },
  coast: { file: "coast.r8.zst", zero: 128, stepsPerPixel: COAST_STEPS },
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

const POINTS_PER_PIXEL = 256;

/** Writes a level's shapes file (format above); returns its size, its arc and point counts, and missing counties. */
async function writeShapes(level: (typeof LEVELS)[number]) {
  const { topo, arcs } = await loadTopology(level);
  const byId = new Map(topo.objects.subregions!.geometries.map((g) => [g.properties.id, g]));
  const missing = counties.filter((c) => !byId.has(c.id)).map((c) => c.id);
  const none: Geometry = { type: "MultiPolygon", arcs: [], properties: { id: "" } };
  const shapes = counties.map((c) => byId.get(c.id) ?? none);
  shapes.push(...topo.objects.lakes!.geometries);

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
  const { raw, bytes, arcs, points, missing } = await writeShapes(level);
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
