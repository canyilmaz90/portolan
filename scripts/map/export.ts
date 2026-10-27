// The trial's map export: learn-cc's built counties of 1483 as shapes to draw, a county-id image to pick with, and
// a table of counties and holders.
//
//   node scripts/map/export.ts --from ../learn-cc
//
// Reads learn-cc's built map (public/map/world-{lo,mid,hi,max}.topo.json, meta.json) and its 1483 content
// (data/content/), and writes godot/data/map/: shapes_<level>.bin.zst, county_ids.rg8.zst and counties.json. A
// one-off import for the trial; step 3 ports learn-cc's pipeline itself.
//
// Everything is in the image's pixels: Miller cylindrical, east-west wrapping, 84°N to about 57.8°S, WIDTH x HEIGHT.
// County n is counties[n - 1] in the table; 0 is water.
//
// The image: row-major from the top, two bytes per pixel (low byte, high byte) of a county number.
//
// A shapes file (one per detail level, read by crates/mapmesh): little-endian i32s throughout.
//   "PSH1", points per pixel, county count, lake count, arc count;
//   each arc: its point count, then x, y of its first point and the deltas to each next one;
//   each county, then each lake: its polygon count; per polygon its ring count (the outer ring first, then holes);
//   per ring its arc count and the arcs (~i for arc i reversed).

import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync, zstdCompressSync } from "node:zlib";
import mapshaper from "mapshaper";

const WIDTH = 8192;
const HEIGHT = 4096;
const LAT_TOP = 84;
/** Stateless land in the preview, as in learn-cc. */
const STATELESS = [214, 211, 204];
const WATER = [38, 62, 88];

type Ring = [number, number][];
type Topology = {
  /** In lon/lat (written without quantization). */
  arcs: [number, number][][];
  objects: Record<string, { geometries: { type: string; arcs: number[][] | number[][][]; properties: { id: string } }[] }>;
};

const args = process.argv.slice(2);
const from = args[args.indexOf("--from") + 1];
if (!args.includes("--from") || !from) throw new Error("usage: node scripts/map/export.ts --from <learn-cc> [--preview <png>]");
const preview = args.includes("--preview") ? args[args.indexOf("--preview") + 1] : undefined;
const outDir = new URL("../../godot/data/map/", import.meta.url).pathname;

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
    { "in.json": readFileSync(join(from!, `public/map/world-${level}.topo.json`), "utf8") },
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
function fill(shape: Ring[], value: number): number {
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
      if (to > from) ids.fill(value, row * WIDTH + from, row * WIDTH + to);
      painted += Math.max(0, to - from);
    }
  }
  return painted;
}

// --- Content ---------------------------------------------------------------------------------------------------

type Meta = { subregions: { id: string; name: string; region: string; label: [number, number] }[] };
type Nation = { id: string; name: string; color: string; overlord?: string; playable: boolean };
type Province = { id: string; owner: string | null; counties: { id: string }[] };

const meta = JSON.parse(readFileSync(join(from, "public/map/meta.json"), "utf8")) as Meta;
const contentDir = join(from, "data/content");
const nations = readdirSync(join(contentDir, "nations"))
  .filter((f) => f.endsWith(".json"))
  .map((f) => JSON.parse(readFileSync(join(contentDir, "nations", f), "utf8")) as Nation)
  .sort((a, b) => (a.id < b.id ? -1 : 1));
const nationIndex = new Map(nations.map((n, i) => [n.id, i]));
const ownerOf = new Map<string, string | null>();
for (const area of readdirSync(join(contentDir, "provinces"))) {
  for (const f of readdirSync(join(contentDir, "provinces", area)).filter((f) => f.endsWith(".json"))) {
    const p = JSON.parse(readFileSync(join(contentDir, "provinces", area, f), "utf8")) as Province;
    for (const c of p.counties) ownerOf.set(c.id, p.owner);
  }
}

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

// --- Output ----------------------------------------------------------------------------------------------------

mkdirSync(outDir, { recursive: true });
const raw = Buffer.from(ids.buffer, ids.byteOffset, ids.byteLength);
const packed = zstdCompressSync(raw);
writeFileSync(join(outDir, "county_ids.rg8.zst"), packed);

const holderOf = (countyId: string): number | null => {
  const owner = ownerOf.get(countyId) ?? null;
  if (owner === null) return null;
  const i = nationIndex.get(owner);
  if (i === undefined) throw new Error(`county ${countyId}: unknown holder ${owner}`);
  return i;
};
const table = {
  format: 1,
  source: "learn-cc's map and content of 1483",
  image: {
    file: "county_ids.rg8.zst",
    width: WIDTH,
    height: HEIGHT,
    projection: "miller",
    latTop: LAT_TOP,
    latBottom: Number(latBottom.toFixed(4)),
  },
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
writeFileSync(join(outDir, "counties.json"), JSON.stringify({ ...table, shapes: shapeFiles }));

const sizes = Array.from(pixels.subarray(1)).sort((a, b) => a - b);
console.log(
  `${counties.length} counties, ${nations.length} holders, ${WIDTH}x${HEIGHT} (${latBottom.toFixed(1)}° to ${LAT_TOP}°) ` +
    `in ${(rasterMs / 1000).toFixed(1)} s; county_ids ${(packed.length / 1e6).toFixed(1)} MB zstd`,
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
