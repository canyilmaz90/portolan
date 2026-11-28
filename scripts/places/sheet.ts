// A review sheet of the places of 1490 over the land (build/places/places.json, from npm run places:build): the
// relief shaded, the water, today's woods, the marshes of 1490 hatched, the counties' outlines, the seats as squares,
// the towns as rings sized by their people and named, the villages as dots.
//
//   npm run places:sheet -- <out.png> <west> <south> <east> <north> [pixels per map pixel]
//   e.g. npm run places:sheet -- build/places/north.png 6.6 43.2 13.8 46.6 10

import { readFileSync } from "node:fs";
import type { MultiPolygon, Polygon } from "geojson";
import sharp from "sharp";
import { feature } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import { loadContent } from "../content/load.ts";
import { OUT_TOPO } from "../map/paths.ts";
import { type CountyReview, MARSHES, REVIEW } from "./build.ts";
import { loadGround, project, readRivers } from "./ground.ts";

const [file, ...rest] = process.argv.slice(2);
if (!file || rest.length < 4) throw new Error("usage: sheet.ts <out.png> <west> <south> <east> <north> [scale]");
const [west, south, east, north] = rest.slice(0, 4).map(Number) as [number, number, number, number];
const S = Number(rest[4] ?? 10);
const [mx0, my0] = project(west, north);
const [mx1, my1] = project(east, south);
const W = Math.round((mx1 - mx0) * S);
const H = Math.round((my1 - my0) * S);
const ground = await loadGround({ x0: Math.floor(mx0) - 2, y0: Math.floor(my0) - 2, x1: Math.ceil(mx1) + 2, y1: Math.ceil(my1) + 2 });
const at = (px: number, py: number): [number, number] => [mx0 + (px + 0.5) / S, my0 + (py + 0.5) / S];

// The land: parchment shaded by the relief, woods greener, water blue.
const raster = Buffer.alloc(W * H * 3);
for (let py = 0; py < H; py++) {
  for (let px = 0; px < W; px++) {
    const [x, y] = at(px, py);
    const i = (py * W + px) * 3;
    if (ground.shore(x, y) < 0) {
      raster[i] = 150;
      raster[i + 1] = 178;
      raster[i + 2] = 196;
      continue;
    }
    const e = 0.25;
    const dx = ground.height(x + e, y) - ground.height(x - e, y);
    const dy = ground.height(x, y + e) - ground.height(x, y - e);
    const shade = Math.max(0.55, Math.min(1.15, 1 + (-dx - dy) / 900));
    const h = ground.height(x, y);
    const t = ground.trees(x, y);
    const high = Math.min(1, h / 2200);
    let [r, g, b] = [232 - 30 * high, 222 - 25 * high, 196 - 10 * high];
    r = r * (1 - 0.35 * t) + 150 * 0.35 * t;
    g = g * (1 - 0.35 * t) + 172 * 0.35 * t;
    b = b * (1 - 0.35 * t) + 128 * 0.35 * t;
    raster[i] = Math.min(255, r * shade);
    raster[i + 1] = Math.min(255, g * shade);
    raster[i + 2] = Math.min(255, b * shade);
  }
}

const sx = (x: number) => ((x - mx0) * S).toFixed(1);
const sy = (y: number) => ((y - my0) * S).toFixed(1);
const ring = (r: number[][]) => `M${r.map(([lon, lat]) => { const [x, y] = project(lon!, lat!); return `${sx(x)},${sy(y)}`; }).join("L")}Z`;
const parts: string[] = [];
parts.push(`<defs><pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><line x1="0" y1="0" x2="0" y2="8" stroke="#3d6f8a" stroke-width="1.5" opacity="0.6"/></pattern></defs>`);
for (const m of (JSON.parse(readFileSync(MARSHES, "utf8")) as { marshes: { ring: number[][] }[] }).marshes) {
  parts.push(`<path d="${ring(m.ring)}" fill="url(#hatch)" stroke="#3d6f8a" stroke-width="1" opacity="0.9"/>`);
}
// The rivers as the map draws them (their width as drawn, not their meanders).
for (const r of readRivers()) {
  if (!r.points.some(([x, y]) => x >= mx0 - 2 && x <= mx1 + 2 && y >= my0 - 2 && y <= my1 + 2)) continue;
  const d = `M${r.points.map(([x, y]) => `${sx(x)},${sy(y)}`).join("L")}`;
  parts.push(`<path d="${d}" fill="none" stroke="#5f8fb0" stroke-width="${Math.max(1, (0.1 + 0.12 * r.weight) * S).toFixed(1)}" stroke-linecap="round" stroke-linejoin="round"/>`);
}
// The counties' outlines.
const topo = JSON.parse(readFileSync(OUT_TOPO("hi"), "utf8")) as Topology;
const subs = feature(topo, topo.objects.subregions as GeometryCollection);
for (const f of subs.features) {
  const g = f.geometry as Polygon | MultiPolygon;
  const polys = g.type === "Polygon" ? [g.coordinates] : g.coordinates;
  const d = polys
    .filter((p) => p[0]!.some(([lon, lat]) => lon! >= west - 1 && lon! <= east + 1 && lat! >= south - 1 && lat! <= north + 1))
    .map((p) => p.map(ring).join(""))
    .join("");
  if (d) parts.push(`<path d="${d}" fill="none" stroke="#6b4a2b" stroke-width="1.1" opacity="0.7"/>`);
}
const { counties } = JSON.parse(readFileSync(REVIEW, "utf8")) as { counties: CountyReview[] };
const content = loadContent();
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
const labels: string[] = [];
for (const c of counties) {
  for (const v of c.villages) parts.push(`<circle cx="${sx(v.x)}" cy="${sy(v.y)}" r="${(1.2 + Math.sqrt(v.pop / 400)).toFixed(1)}" fill="#3b3024"/>`);
  for (const t of c.towns) {
    const r = 2.5 + Math.sqrt(t.pop / 500);
    parts.push(`<circle cx="${sx(t.x)}" cy="${sy(t.y)}" r="${r.toFixed(1)}" fill="#b0452b" stroke="#2b1a10" stroke-width="1"/>`);
    labels.push(`<text x="${(Number(sx(t.x)) + r + 2).toFixed(1)}" y="${(Number(sy(t.y)) + 4).toFixed(1)}" font-size="11">${esc(t.name)}</text>`);
  }
  const seat = content.counties[c.id]!.seat;
  const [x, y] = project(...seat);
  const r = 4 + Math.sqrt(c.seatPop / 1500);
  parts.push(`<rect x="${(Number(sx(x)) - r).toFixed(1)}" y="${(Number(sy(y)) - r).toFixed(1)}" width="${(2 * r).toFixed(1)}" height="${(2 * r).toFixed(1)}" fill="#7a1f12" stroke="#fff3dc" stroke-width="1.2"/>`);
  labels.push(`<text x="${(Number(sx(x)) + r + 2).toFixed(1)}" y="${(Number(sy(y)) + 5).toFixed(1)}" font-size="14" font-weight="bold">${esc(c.name)}</text>`);
}
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}">${parts.join("")}<g font-family="DejaVu Sans, sans-serif" fill="#1d140c" stroke="#f6eedd" stroke-width="2.5" paint-order="stroke">${labels.join("")}</g></svg>`;
await sharp(raster, { raw: { width: W, height: H, channels: 3 } })
  .composite([{ input: Buffer.from(svg), top: 0, left: 0 }])
  .png()
  .toFile(file);
console.log(`${file}: ${W} x ${H}`);
