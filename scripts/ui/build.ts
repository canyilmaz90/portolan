// Draws the interface's art into godot/ui/art/ (committed): the vellum the panels are written on, the gilded frame
// around them, the tooled leather band behind their titles, the gilt medallions and slot tiles that clickable symbols
// sit on, the astrolabe that keeps the time, the wind rose, and the painting behind the opening menu. Gold is shaded
// here as relief from height fields lit from the upper left (bevel, gloss and shadow), so it reads as metal worked by
// hand. Sources (data/ui/sources.json) come from `npm run ui:download` into data/raw/ui/; their credits go to
// godot/ui/art/CREDITS.md.
// Usage: npm run ui:build

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import sharp from "sharp";

const root = join(import.meta.dirname, "../..");
const raw = join(root, "data/raw/ui");
const out = join(root, "godot/ui/art");
mkdirSync(out, { recursive: true });

type Field = Float32Array;

/** An SVG (or any image) drawn into w×h and read back as coverage, 0 to 1 (from alpha, or darkness if opaque). */
async function coverage(input: Buffer, w: number, h: number, fit: "fill" | "contain" = "contain", byDark = false): Promise<Field> {
  const { data } = await sharp(input, { density: 300, limitInputPixels: false })
    .resize(w, h, { fit, background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  const f = new Float32Array(w * h);
  for (let i = 0; i < w * h; i++) {
    const a = data[i * 4 + 3]! / 255;
    const dark = 1 - (data[i * 4]! + data[i * 4 + 1]! + data[i * 4 + 2]!) / 765;
    f[i] = byDark ? a * dark : a;
  }
  return f;
}

/** A box blur of radius r, three times over (close to a gaussian). */
function blur(f: Field, w: number, h: number, r: number): Field {
  if (r < 1) return f.slice();
  let a = f.slice();
  let b = new Float32Array(w * h);
  for (let pass = 0; pass < 3; pass++) {
    for (let y = 0; y < h; y++) {
      let sum = 0;
      for (let x = -r; x <= r; x++) sum += a[y * w + Math.min(w - 1, Math.max(0, x))]!;
      for (let x = 0; x < w; x++) {
        b[y * w + x] = sum / (2 * r + 1);
        sum += a[y * w + Math.min(w - 1, x + r + 1)]! - a[y * w + Math.max(0, x - r)]!;
      }
    }
    for (let x = 0; x < w; x++) {
      let sum = 0;
      for (let y = -r; y <= r; y++) sum += b[Math.min(h - 1, Math.max(0, y)) * w + x]!;
      for (let y = 0; y < h; y++) {
        a[y * w + x] = sum / (2 * r + 1);
        sum += b[Math.min(h - 1, y + r + 1) * w + x]! - b[Math.max(0, y - r) * w + x]!;
      }
    }
  }
  return a;
}

/** A tiny repeatable noise, 0 to 1, from a pixel's place. */
function grain(x: number, y: number, seed = 0): number {
  let n = (x * 374761393 + y * 668265263 + seed * 2147483647) | 0;
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967295;
}

/** Old gold: deep brown in the hollows, warm ochre on the faces, pale straw where the light catches. */
const GOLD: [number, number, number][] = [
  [34, 21, 8],
  [92, 62, 24],
  [152, 110, 48],
  [204, 164, 88],
  [244, 222, 158],
];

function ramp(stops: [number, number, number][], t: number): [number, number, number] {
  const x = Math.min(0.9999, Math.max(0, t)) * (stops.length - 1);
  const i = Math.floor(x);
  const f = x - i;
  const a = stops[i]!;
  const b = stops[i + 1]!;
  return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
}

interface Lit {
  /** How steep the relief reads. */
  relief?: number;
  /** Brighter (above 1) or duller gold. */
  shine?: number;
  /** Grey metal instead of gold, 0 to 1. */
  grey?: number;
}

/** Height (0 to 1) shaded as gilt metal lit from the upper left, with `alpha` as coverage; RGBA. */
function gilt(height: Field, alpha: Field, w: number, h: number, lit: Lit = {}): Buffer {
  const k = lit.relief ?? 6;
  const shine = lit.shine ?? 1;
  const L = norm([-0.55, -0.7, 0.9]);
  const wide = blur(height, w, h, Math.max(2, Math.round(w / 64)));
  const px = Buffer.alloc(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      const hx = (height[y * w + Math.min(w - 1, x + 1)]! - height[y * w + Math.max(0, x - 1)]!) * 0.5 * k;
      const hy = (height[Math.min(h - 1, y + 1) * w + x]! - height[Math.max(0, y - 1) * w + x]!) * 0.5 * k;
      const n = norm([-hx, -hy, 1]);
      const diffuse = Math.max(0, dot(n, L));
      const r = [2 * dot(n, L) * n[0]! - L[0]!, 2 * dot(n, L) * n[1]! - L[1]!, 2 * dot(n, L) * n[2]! - L[2]!];
      const spec = Math.pow(Math.max(0, r[2]!), 22);
      // Hollows lie in shade.
      const hollow = Math.min(0.45, Math.max(0, (wide[i]! - height[i]!) * 1.6));
      let c = ramp(GOLD, (diffuse * 0.85 + 0.12) * shine - hollow);
      c = [c[0] + spec * 140 * shine, c[1] + spec * 120 * shine, c[2] + spec * 80 * shine];
      const g = 0.96 + grain(x, y) * 0.08;
      if (lit.grey) {
        const l = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) * 0.9;
        c = [c[0] + (l - c[0]) * lit.grey, c[1] + (l - c[1]) * lit.grey, c[2] + (l - c[2]) * lit.grey];
      }
      px[i * 4] = clamp(c[0] * g);
      px[i * 4 + 1] = clamp(c[1] * g);
      px[i * 4 + 2] = clamp(c[2] * g);
      px[i * 4 + 3] = clamp(alpha[i]! * 255);
    }
  }
  return px;
}

const clamp = (v: number): number => Math.max(0, Math.min(255, Math.round(v)));
const dot = (a: number[], b: number[]): number => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!;
function norm(v: number[]): number[] {
  const l = Math.hypot(v[0]!, v[1]!, v[2]!);
  return [v[0]! / l, v[1]! / l, v[2]! / l];
}

async function save(px: Buffer, w: number, h: number, name: string): Promise<void> {
  await sharp(px, { raw: { width: w, height: h, channels: 4 } }).png({ compressionLevel: 9 }).toFile(join(out, name));
}

/** Lays `over` (RGBA) onto `under` (RGBA), both w×h. */
function over(under: Buffer, top: Buffer): Buffer {
  const outPx = Buffer.alloc(under.length);
  for (let i = 0; i < under.length; i += 4) {
    const a = top[i + 3]! / 255;
    const b = under[i + 3]! / 255;
    const oa = a + b * (1 - a);
    for (let c = 0; c < 3; c++) outPx[i + c] = oa ? clamp((top[i + c]! * a + under[i + c]! * b * (1 - a)) / oa) : 0;
    outPx[i + 3] = clamp(oa * 255);
  }
  return outPx;
}

/** A soft shadow of `alpha`, shifted down and right. */
function shadow(alpha: Field, w: number, h: number, r: number, dx: number, dy: number, strength: number): Buffer {
  const soft = blur(alpha, w, h, r);
  const px = Buffer.alloc(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const sx = Math.min(w - 1, Math.max(0, x - dx));
      const sy = Math.min(h - 1, Math.max(0, y - dy));
      px[(y * w + x) * 4 + 3] = clamp(soft[sy * w + sx]! * 255 * strength);
    }
  }
  return px;
}

// The bead of a moulding: a half-round profile `width` wide centred at `at`, as a height 0 to 1.
const bead = (d: number, at: number, width: number): number => {
  const t = (d - at) / (width / 2);
  return Math.abs(t) < 1 ? Math.sqrt(1 - t * t) : 0;
};

// ---- Frames: a gilded moulding with an ornament in each corner and a thin red rule inside (nine-patches): the panels'
// frame, and a smaller one for the realm's banner ----

const FRAME_MARGIN = 72;

/** A frame s pixels square: its moulding `band` wide (scaled from the panels'), ornaments `orn` across. */
async function frame(name: string, s: number, band: number, orn: number, rule: boolean): Promise<void> {
  const k = band / 18;
  const height = new Float32Array(s * s);
  const alpha = new Float32Array(s * s);
  const off = Math.max(2, Math.round(4 * k)); // room for the shadow outside
  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const d = Math.min(x, y, s - 1 - x, s - 1 - y) - off;
      if (d < 0 || d > band) continue;
      // An outer bead carved as a twisted rope, a hollow, and a plain inner bead.
      const along = Math.abs(x - s / 2) > Math.abs(y - s / 2) ? y : x;
      const twist = 0.75 + 0.25 * Math.sin((along + d * 1.2) * 0.9 / k);
      let hgt = bead(d, 4.5 * k, 9 * k) * twist + Math.max(0, 0.3 - Math.abs(d - 11 * k) * 0.07 / k) + bead(d, 15.5 * k, 4 * k) * 0.7;
      if (d > 17.5 * k) hgt = 0.2;
      height[y * s + x] = hgt;
      alpha[y * s + x] = Math.min(1, d + 1, band - d + 1);
    }
  }
  // Corner ornaments (an antique corner bracket, CC0), raised, in each corner.
  const cornerSvg = readFileSync(join(raw, "corner.svg"));
  const mask = await coverage(cornerSvg, orn, orn);
  const lift = blur(mask, orn, orn, 1);
  for (const [fx, fy] of [[false, false], [true, false], [false, true], [true, true]] as const) {
    for (let y = 0; y < orn; y++) {
      for (let x = 0; x < orn; x++) {
        const m = mask[y * orn + x]!;
        if (m <= 0.02) continue;
        const X = fx ? s - 1 - (x + off) : x + off;
        const Y = fy ? s - 1 - (y + off) : y + off;
        const i = Y * s + X;
        height[i] = Math.max(height[i]!, 0.3 + lift[y * orn + x]! * 0.9);
        alpha[i] = Math.max(alpha[i]!, m);
      }
    }
  }
  let px = gilt(blur(height, s, s, 1), alpha, s, s, { relief: 7 });
  if (rule) {
    // The red rule just inside the moulding.
    for (let y = 0; y < s; y++) {
      for (let x = 0; x < s; x++) {
        const d = Math.min(x, y, s - 1 - x, s - 1 - y) - off;
        if (d >= band + 3 && d < band + 5 && alpha[y * s + x]! < 0.5) {
          const i = (y * s + x) * 4;
          [px[i], px[i + 1], px[i + 2], px[i + 3]] = [150, 32, 28, 220];
        }
      }
    }
  }
  px = over(shadow(alpha, s, s, Math.max(2, Math.round(3 * k)), 2, 3, 0.75), px);
  await save(px, s, s, name);
}
await frame("frame.png", 224, 18, 66, true);
await frame("frame_small.png", 112, 12, 34, false);

// ---- The parchment: vellum from a crumpled paper's grain (CC0), tinted, mottled, repeating seamlessly ----

const PARCH = 1024;
{
  const { data, info } = await sharp(join(raw, "paper/Paper003_1K-JPG_Color.jpg")).resize(PARCH, PARCH).greyscale().raw().toBuffer({ resolveWithObject: true });
  let mean = 0;
  for (let i = 0; i < data.length; i++) mean += data[i]!;
  mean /= data.length;
  const px = Buffer.alloc(PARCH * PARCH * 3);
  const base = [233, 219, 186];
  for (let y = 0; y < PARCH; y++) {
    for (let x = 0; x < PARCH; x++) {
      const i = y * info.width + x;
      const crease = (data[i]! - mean) / 40;
      // Mottling from waves with whole periods across the tile, so it repeats without a seam.
      const u = (x / PARCH) * Math.PI * 2;
      const v = (y / PARCH) * Math.PI * 2;
      const mottle =
        0.5 * Math.sin(u * 2 + Math.cos(v * 3) * 0.8) * Math.cos(v * 2 + 0.7) +
        0.3 * Math.sin(u * 5 + v * 3 + 1.3) +
        0.2 * Math.cos(u * 9 - v * 7 + Math.sin(u * 3));
      const f = 1 + crease * 0.09 - Math.max(0, mottle) * 0.06 + (grain(x, y, 7) - 0.5) * 0.035;
      px[(y * PARCH + x) * 3] = clamp(base[0]! * f);
      px[(y * PARCH + x) * 3 + 1] = clamp(base[1]! * f * (1 - Math.max(0, mottle) * 0.015));
      px[(y * PARCH + x) * 3 + 2] = clamp(base[2]! * f * (1 - Math.max(0, mottle) * 0.05));
    }
  }
  await sharp(px, { raw: { width: PARCH, height: PARCH, channels: 3 } }).jpeg({ quality: 88 }).toFile(join(out, "parchment.jpg"));
}

// ---- The title band: dark tooled leather (CC0) with a gilt double rule along its edges (a nine-patch) ----

{
  const w = 512;
  const h = 76;
  const { data } = await sharp(join(raw, "leather/Leather037_1K-JPG_Color.jpg")).resize(w, h, { fit: "cover" }).greyscale().raw().toBuffer({ resolveWithObject: true });
  const px = Buffer.alloc(w * h * 4);
  const height = new Float32Array(w * h);
  const alpha = new Float32Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      const g = data[i]! / 255;
      // Oxblood leather, darker toward its edges.
      const edge = Math.min(y, h - 1 - y) / (h / 2);
      const f = (0.55 + g * 0.6) * (0.75 + 0.25 * Math.min(1, edge * 2));
      px[i * 4] = clamp(92 * f);
      px[i * 4 + 1] = clamp(30 * f);
      px[i * 4 + 2] = clamp(26 * f);
      px[i * 4 + 3] = 255;
      const d = Math.min(y, h - 1 - y);
      const lines = bead(d, 3.5, 4) + bead(d, 8.5, 2.5) * 0.7;
      height[i] = lines;
      alpha[i] = Math.min(1, lines * 3);
    }
  }
  const gold = gilt(height, alpha, w, h, { relief: 5 });
  await save(over(px, gold), w, h, "band.png");
}

// ---- Medallions: a round gilt rim with beads, around dark enamel, in each state ----

async function medallion(name: string, enamel: [number, number, number], lit: Lit, glow = false): Promise<void> {
  const s = 128;
  const c = (s - 1) / 2;
  const height = new Float32Array(s * s);
  const alpha = new Float32Array(s * s);
  const px = Buffer.alloc(s * s * 4);
  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const i = y * s + x;
      const r = Math.hypot(x - c, y - c);
      const a = Math.atan2(y - c, x - c);
      // The rim: an outer bead, a ring of small beads, an inner bead.
      const beads = 0.55 * Math.max(0, Math.cos(a * 24)) ** 3 * bead(r, 50.5, 5);
      height[i] = bead(r, 57, 10) + beads + bead(r, 45.5, 4) * 0.7;
      alpha[i] = Math.min(1, Math.max(0, 62.5 - r)) * (r > 43 ? 1 : 0);
      if (r <= 44.5) {
        // Enamel, lit from above, with a soft gleam.
        const t = (y - c) / 44;
        const gleam = Math.max(0, 1 - Math.hypot(x - c + 14, y - c + 20) / 30) * 0.35;
        const f = 1.1 - t * 0.35 + gleam;
        px[i * 4] = clamp(enamel[0] * f);
        px[i * 4 + 1] = clamp(enamel[1] * f);
        px[i * 4 + 2] = clamp(enamel[2] * f);
        px[i * 4 + 3] = clamp(Math.min(1, 45 - r) * 255);
      }
    }
  }
  let img = over(px, gilt(blur(height, s, s, 1), alpha, s, s, { relief: 7, ...lit }));
  const all = new Float32Array(s * s);
  for (let i = 0; i < s * s; i++) all[i] = Math.max(alpha[i]!, px[i * 4 + 3]! / 255);
  if (glow) {
    // A warm halo for the lit (chosen) one.
    const halo = blur(all, s, s, 5);
    const h = Buffer.alloc(s * s * 4);
    for (let i = 0; i < s * s; i++) [h[i * 4], h[i * 4 + 1], h[i * 4 + 2], h[i * 4 + 3]] = [255, 214, 120, clamp(halo[i]! * 200)];
    img = over(h, img);
  }
  img = over(shadow(all, s, s, 3, 2, 3, 0.7), img);
  await save(img, s, s, name);
}
await medallion("medallion.png", [22, 30, 46], {});
await medallion("medallion_hover.png", [30, 42, 64], { shine: 1.18 });
await medallion("medallion_pressed.png", [14, 18, 28], { shine: 0.8 });
await medallion("medallion_lit.png", [98, 22, 26], { shine: 1.12 }, true);
await medallion("medallion_disabled.png", [40, 40, 42], { grey: 0.85, shine: 0.85 });

// ---- Slot tiles: a square gilt frame around a dark recess ----

async function tile(name: string, inside: [number, number, number], lit: Lit, dashed = false): Promise<void> {
  const s = 112;
  const height = new Float32Array(s * s);
  const alpha = new Float32Array(s * s);
  const px = Buffer.alloc(s * s * 4);
  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const i = y * s + x;
      // Distance in from a rounded square's edge.
      const q = Math.max(Math.abs(x - 55.5), Math.abs(y - 55.5));
      const rr = 10;
      const ex = Math.max(Math.abs(x - 55.5) - (52 - rr), 0);
      const ey = Math.max(Math.abs(y - 55.5) - (52 - rr), 0);
      const d = ex > 0 && ey > 0 ? rr - Math.hypot(ex, ey) : 52 - q;
      if (d < 0) continue;
      const along = Math.abs(x - 55.5) > Math.abs(y - 55.5) ? y : x;
      const gap = dashed && Math.floor(along / 9) % 2 === 1;
      if (d < 9) {
        height[i] = gap ? 0 : bead(d, 4.5, 9);
        alpha[i] = gap ? 0 : Math.min(1, d + 0.5);
      }
      if (d >= 8) {
        const f = 0.8 + (1 - y / s) * 0.35 + Math.min(1, (d - 8) / 10) * 0.1;
        px[i * 4] = clamp(inside[0] * f);
        px[i * 4 + 1] = clamp(inside[1] * f);
        px[i * 4 + 2] = clamp(inside[2] * f);
        px[i * 4 + 3] = clamp(Math.min(1, d - 7.5) * (dashed ? 140 : 255));
      }
    }
  }
  const all = new Float32Array(s * s);
  for (let i = 0; i < s * s; i++) all[i] = Math.max(alpha[i]!, px[i * 4 + 3]! / 255);
  let img = over(px, gilt(blur(height, s, s, 1), alpha, s, s, { relief: 6, ...lit }));
  img = over(shadow(all, s, s, 2, 1, 2, 0.6), img);
  await save(img, s, s, name);
}
await tile("tile.png", [38, 34, 30], {});
await tile("tile_hover.png", [52, 46, 38], { shine: 1.18 });
await tile("tile_empty.png", [60, 50, 36], { shine: 0.9 }, true);
await tile("tile_disabled.png", [52, 50, 48], { grey: 0.85 });

/** The rete, the astrolabe's pierced star map that turns over the plate: the tropic of Capricorn, the ecliptic set
 * off-centre, the equinoctial bar, and flame-shaped pointers to the bright stars. */
const RETE = (() => {
  const c = 256;
  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512"><g fill="none" stroke="#000" stroke-linecap="round">`;
  svg += `<circle cx="${c}" cy="${c}" r="196" stroke-width="10"/>`;
  svg += `<circle cx="${c}" cy="${c - 52}" r="132" stroke-width="9"/><circle cx="${c}" cy="${c - 52}" r="120" stroke-width="3"/>`;
  svg += `<path d="M${c - 196} ${c}H${c + 196} M${c} ${c - 196}V${c + 196}" stroke-width="7"/>`;
  // Scrolls bracing the rings.
  for (const sx of [-1, 1]) {
    svg += `<path d="M${c + sx * 60} ${c + 120} q${sx * 60} -10 ${sx * 70} -70 q${sx * 4} -30 ${sx * -20} -36" stroke-width="5"/>`;
    svg += `<path d="M${c + sx * 150} ${c + 40} q${sx * -30} 40 ${sx * -90} 40" stroke-width="5"/>`;
  }
  svg += `</g><g fill="#000">`;
  // Star pointers: small flames, each from a ring toward its star.
  const stars = [[-150, -120], [150, -110], [-170, 40], [168, 70], [-60, 150], [80, 160], [-110, -20], [120, -30], [0, 120], [-30, -170], [40, -175]];
  for (const [x, y] of stars) {
    const a = Math.atan2(y!, x!);
    const tip = [c + x!, c + y!];
    const base = [c + x! - Math.cos(a) * 34, c + y! - Math.sin(a) * 34];
    const n = [-Math.sin(a) * 9, Math.cos(a) * 9];
    svg += `<path d="M${tip[0]} ${tip[1]}Q${base[0]! + n[0]!} ${base[1]! + n[1]!} ${base[0]} ${base[1]}Q${base[0]! - n[0]! * 0.4} ${base[1]! - n[1]! * 0.4} ${tip[0]} ${tip[1]}Z"/>`;
  }
  svg += `<circle cx="${c}" cy="${c}" r="18"/></g></svg>`;
  return svg;
})();

/** The alidade: a slender rule across the face with a sight at each end and a boss at the pin. */
const ALIDADE = `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512"><g fill="#000">
<path d="M256 26L268 70V442L256 486L244 442V70Z"/><rect x="236" y="96" width="40" height="14" rx="3"/><rect x="236" y="402" width="40" height="14" rx="3"/>
<circle cx="256" cy="256" r="24"/></g><circle cx="256" cy="256" r="9" fill="#fff"/></svg>`;

// ---- The astrolabe: Chaucer's plate (public domain) engraved in a gilt mater, its rete and alidade (CC0) ----

{
  const s = 512;
  const c = (s - 1) / 2;
  const drawn = await coverage(readFileSync(join(raw, "astrolabe.svg")), s, s, "contain", true);
  // The drawing's lines, without its pale fill.
  const plate = drawn.map((v) => Math.max(0, (v - 0.3) / 0.7));
  const height = new Float32Array(s * s);
  const alpha = new Float32Array(s * s);
  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const i = y * s + x;
      const r = Math.hypot(x - c, y - (c + 18));
      // The disc (with its throne and ring at the top, from the drawing), engraved where the drawing has lines.
      const disc = r < 228 ? 1 : 0;
      const line = plate[i]!;
      height[i] = disc ? 0.55 + bead(r, 222, 14) * 0.5 - line * 0.35 : line * 0.8;
      alpha[i] = Math.max(disc * Math.min(1, 228.5 - r), line > 0.2 ? 1 : 0);
    }
  }
  const px = gilt(blur(height, s, s, 1), alpha, s, s, { relief: 5 });
  // Engraved lines hold black (niello), as on the brass of the age.
  for (let i = 0; i < s * s; i++) {
    const r = Math.hypot((i % s) - c, Math.floor(i / s) - (c + 18));
    const k = r < 228 ? 1 - plate[i]! * 0.7 : 1;
    px[i * 4] = clamp(px[i * 4]! * k);
    px[i * 4 + 1] = clamp(px[i * 4 + 1]! * k);
    px[i * 4 + 2] = clamp(px[i * 4 + 2]! * k);
  }
  await save(over(shadow(alpha, s, s, 4, 3, 5, 0.6), px), s, s, "astrolabe.png");
  for (const [part, svg] of [["rete", RETE], ["alidade", ALIDADE]] as const) {
    const m = await coverage(Buffer.from(svg), s, s);
    const hgt = blur(m, s, s, 1);
    const img = gilt(hgt, m, s, s, { relief: 10, shine: 1.12 });
    await save(over(shadow(m, s, s, 3, 3, 4, 0.75), img), s, s, `${part}.png`);
  }
}

// ---- The wind rose of Jorge de Aguiar's chart (1492), and the opening menu's painting ----

await sharp(readFileSync(join(raw, "rose.svg")), { density: 300 }).resize(512, 512, { fit: "contain", background: { r: 0, g: 0, b: 0, alpha: 0 } }).png().toFile(join(out, "rose.png"));
await sharp(join(raw, "painting.jpg")).resize(2560).jpeg({ quality: 86 }).toFile(join(out, "painting.jpg"));
// Godot's boot splash must be a PNG: the painting again, smaller, in 256 colours.
await sharp(join(raw, "painting.jpg")).resize(1440).png({ palette: true, colours: 256, dither: 0.6, compressionLevel: 9 }).toFile(join(out, "splash.png"));

// ---- Credits ----

interface Source {
  name: string;
  title: string;
  page: string;
  author: string;
  license: string;
}
const sources = JSON.parse(readFileSync(join(root, "data/ui/sources.json"), "utf8")) as Source[];
writeFileSync(
  join(out, "CREDITS.md"),
  "The interface's art is drawn by scripts/ui/build.ts (never edited by hand) from these sources; gilt, leather and\n" +
    "vellum are shaded there. The wind rose (CC BY 2.5) keeps its licence.\n\n" +
    sources.map((s) => `- ${s.name}: "${s.title}" by ${s.author}, ${s.license}, ${s.page}`).join("\n") +
    "\n",
);
console.log(`drew the interface's art into godot/ui/art/ (frame margin ${FRAME_MARGIN})`);
