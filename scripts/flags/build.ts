// Draws every nation's banner from its arms in data/content/nations/ (the schema is crates/content's `Arms`) into
// godot/ui/flags/<nation>.png, 480×320 and flat: Godot gives them their cloth (godot/ui/flag.gdshader). The figures
// are heraldic charges from Wikimedia Commons (data/flags/charges.json, fetched by `npm run flags:download` into
// data/raw/flags/) or drawn for Portolan (data/flags/drawn/), each recoloured to its tincture. Also writes
// godot/ui/flags/CREDITS.md (each figure used, its author and licence) and build/flags/sheet.png (every banner,
// named, for looking them over).
// Usage: npm run flags:build [-- <nation>...]

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import sharp, { type OverlayOptions } from "sharp";
import { type Arms, type Charge, type Figure, arrange, boxOf, divisionSvg, ordinarySvg, partRects, shieldPath, tincture } from "./arms.ts";

const root = join(import.meta.dirname, "../..");
const W = 480;
const H = 320;

const figures = new Map<string, Figure>(
  (JSON.parse(readFileSync(join(root, "data/flags/charges.json"), "utf8")) as Figure[]).map((f) => [f.id, f]),
);
const svgCache = new Map<string, string>();

/** A figure's SVG as drawn or downloaded. */
function figureSvg(id: string): string {
  const cached = svgCache.get(id);
  if (cached) return cached;
  const figure = figures.get(id);
  if (!figure) throw new Error(`no figure "${id}" in data/flags/charges.json`);
  const path = figure.drawn ? join(root, "data/flags/drawn", `${id}.svg`) : join(root, "data/raw/flags", `${id}.svg`);
  if (!existsSync(path)) throw new Error(`${path} is missing: run npm run flags:download`);
  const svg = readFileSync(path, "utf8");
  svgCache.set(id, svg);
  return svg;
}

/** Replaces each of `from`'s colours (#rgb or #rrggbb, any case) in an SVG with its target, all at once. */
function recolour(svg: string, swaps: [string[], string][]): string {
  const target = new Map<string, string>();
  for (const [colours, to] of swaps) for (const c of colours) if (c !== "default") target.set(long(c), to);
  return svg.replace(/#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b|\b(?:white|black)\b(?=["';\s])/g, (m) => target.get(long(m)) ?? m);
}

function long(colour: string): string {
  const c = colour.toLowerCase();
  if (c === "white") return "#ffffff";
  if (c === "black") return "#000000";
  return c.length === 4 ? `#${c[1]}${c[1]}${c[2]}${c[2]}${c[3]}${c[3]}` : c;
}

const figureCache = new Map<string, Buffer>();

/** A charge's figure in its tincture, trimmed to its drawing, fitted inside w×h (keeping its shape). */
async function figurePng(charge: Charge, field: string | undefined, w: number, h: number): Promise<Buffer> {
  const key = `${charge.charge}|${charge.tincture}|${field}|${Math.round(w)}x${Math.round(h)}`;
  const size = Math.max(w, h);
  const cached = figureCache.get(key);
  if (cached) return cached;
  const figure = figures.get(charge.charge)!;
  let svg = figureSvg(charge.charge);
  if (charge.tincture !== "proper") {
    const colour = tincture(charge.tincture);
    // Claws and tongue are gules, unless the figure or the field is: then azure (or, on azure).
    const reds = [charge.tincture, field].includes("gules");
    const armed = tincture(reds ? (charge.tincture === "azure" || field === "azure" ? "or" : "azure") : "gules");
    const outline = charge.tincture === "sable" ? "#4a4744" : "#1d1b1a";
    const ground = tincture(field && field !== "ermine" ? field : "argent");
    svg = recolour(svg, [
      [figure.body ?? [], colour],
      [figure.armed ?? [], armed],
      [figure.outline ?? [], outline],
      [figure.ground ?? [], ground],
      [figure.clear ?? [], "none"],
    ]);
    // A drawing's unstated fill is black: give the root the colour that "default" stands for.
    const unstated = figure.body?.includes("default") ? colour : figure.ground?.includes("default") ? ground : undefined;
    if (unstated) svg = svg.replace(/<svg\b/, `<svg fill="${unstated}"`);
  } else if (figure.clear) {
    svg = recolour(svg, [[figure.clear, "none"]]);
  }
  // Rendered at three times the size it's shown at (whatever size the drawing declares), then trimmed and scaled.
  const probe = await sharp(Buffer.from(svg), { limitInputPixels: false }).metadata();
  const density = Math.min(4800, (72 * size * 3) / Math.max(probe.width!, probe.height!));
  const big = await sharp(Buffer.from(svg), { density, limitInputPixels: false }).png().toBuffer();
  const trimmed = await sharp(big).trim({ threshold: 1 }).toBuffer();
  const png = await sharp(trimmed)
    .resize(Math.max(1, Math.round(w)), Math.max(1, Math.round(h)), {
      fit: "inside",
      kernel: "lanczos3",
    })
    .png()
    .toBuffer();
  figureCache.set(key, png);
  return png;
}

/** Draws arms into a w×h PNG. */
async function draw(arms: Arms, w: number, h: number): Promise<Buffer> {
  const layers: OverlayOptions[] = [];
  if (arms.parts) {
    for (const [part, r] of partRects(arms.parts, w, h).map((r, i) => [arms.parts!.arms[i]!, r] as const)) {
      layers.push({ input: await draw(part, Math.round(r.w), Math.round(r.h)), left: Math.round(r.x), top: Math.round(r.y) });
    }
  }
  const field = arms.field;
  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">`;
  if (field) svg += fieldSvg(field, w, h);
  if (arms.division) svg += divisionSvg(arms.division, w, h);
  for (const o of arms.ordinaries ?? []) svg += ordinarySvg(o, w, h, ermineSpot);
  svg += "</svg>";
  const base = await sharp(Buffer.from(svg)).png().toBuffer();
  layers.unshift({ input: base, left: 0, top: 0 });
  for (const charge of arms.charges ?? []) {
    const box = boxOf(charge.at ?? "center", arms, w, h);
    for (const spot of arrange(charge, box, arms, w, h)) {
      let png = await figurePng(charge, field, spot.w, spot.h);
      if (charge.turned) png = await sharp(png).flop().toBuffer();
      if (spot.angle) png = await sharp(png).rotate(spot.angle, { background: { r: 0, g: 0, b: 0, alpha: 0 } }).toBuffer();
      const meta = await sharp(png).metadata();
      const left = Math.round(spot.x - meta.width! / 2);
      const top = Math.round(spot.y - meta.height! / 2);
      layers.push(...(await clipped(png, left, top, w, h)));
    }
  }
  if (arms.inescutcheon) {
    const iw = Math.round(h * 0.36);
    const ih = Math.round(h * 0.44);
    const inner = await draw(arms.inescutcheon, iw, ih);
    const path = shieldPath(iw, ih);
    const mask = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${iw}" height="${ih}"><path d="${path}" fill="#fff"/></svg>`);
    const shield = await sharp(inner).composite([{ input: mask, blend: "dest-in" }]).png().toBuffer();
    const rim = Buffer.from(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${iw}" height="${ih}"><path d="${path}" fill="none" stroke="#1d1b1a" stroke-width="${(h / 120).toFixed(2)}"/></svg>`,
    );
    const left = Math.round((w - iw) / 2);
    const top = Math.round((h - ih) / 2);
    layers.push({ input: shield, left, top }, { input: rim, left, top });
  }
  return sharp({ create: { width: w, height: h, channels: 4, background: { r: 0, g: 0, b: 0, alpha: 0 } } })
    .composite(layers)
    .png()
    .toBuffer();
}

/** A figure placed at (left, top), cut to the w×h canvas (sharp refuses overlays that stick out). */
async function clipped(png: Buffer, left: number, top: number, w: number, h: number): Promise<OverlayOptions[]> {
  const meta = await sharp(png).metadata();
  const x0 = Math.max(0, -left);
  const y0 = Math.max(0, -top);
  const x1 = Math.min(meta.width!, w - left);
  const y1 = Math.min(meta.height!, h - top);
  if (x1 <= x0 || y1 <= y0) return [];
  if (x0 === 0 && y0 === 0 && x1 === meta.width && y1 === meta.height) return [{ input: png, left, top }];
  const cut = await sharp(png).extract({ left: x0, top: y0, width: x1 - x0, height: y1 - y0 }).toBuffer();
  return [{ input: cut, left: left + x0, top: top + y0 }];
}

/** The field: a tincture, or ermine (argent strewn with ermine spots). */
function fieldSvg(field: string, w: number, h: number): string {
  if (field !== "ermine") return `<rect width="${w}" height="${h}" fill="${tincture(field)}"/>`;
  let svg = `<rect width="${w}" height="${h}" fill="${tincture("argent")}"/>`;
  const step = h / 3.6;
  for (let row = 0; row * step < h + step; row++) {
    for (let col = 0; col * step < w + step; col++) {
      const x = col * step + (row % 2 ? step / 2 : 0) + step / 4;
      const y = row * step + step / 3;
      svg += ermineSpot(x, y, step * 0.6, tincture("sable"));
    }
  }
  return svg;
}

/** An ermine spot centred at (x, y), `size` high: three dots over a flared tail. */
function ermineSpot(x: number, y: number, size: number, colour: string): string {
  const s = size;
  const d = s * 0.13;
  return (
    `<g fill="${colour}"><circle cx="${x}" cy="${y - s * 0.38}" r="${d}"/><circle cx="${x - s * 0.17}" cy="${y - s * 0.22}" r="${d}"/>` +
    `<circle cx="${x + s * 0.17}" cy="${y - s * 0.22}" r="${d}"/>` +
    `<path d="M${x} ${y - s * 0.16} C${x - s * 0.08} ${y + s * 0.1} ${x - s * 0.26} ${y + s * 0.38} ${x - s * 0.3} ${y + s * 0.5} ` +
    `L${x} ${y + s * 0.34} L${x + s * 0.3} ${y + s * 0.5} C${x + s * 0.26} ${y + s * 0.38} ${x + s * 0.08} ${y + s * 0.1} ${x} ${y - s * 0.16}Z"/></g>`
  );
}

interface Nation {
  id: string;
  name: string;
  flag: Arms;
}

const nationsDir = join(root, "data/content/nations");
const only = new Set(process.argv.slice(2));
const nations = readdirSync(nationsDir)
  .filter((f) => f.endsWith(".json"))
  .sort()
  .map((f) => JSON.parse(readFileSync(join(nationsDir, f), "utf8")) as Nation)
  .filter((n) => only.size === 0 || only.has(n.id));
const out = join(root, "godot/ui/flags");
mkdirSync(out, { recursive: true });
const used = new Set<string>();
const sheet: { name: string; png: Buffer }[] = [];
for (const n of nations) {
  const collect = (a: Arms): void => {
    for (const c of a.charges ?? []) used.add(c.charge);
    for (const p of a.parts?.arms ?? []) collect(p);
    if (a.inescutcheon) collect(a.inescutcheon);
  };
  collect(n.flag);
  const png = await draw(n.flag, W, H);
  writeFileSync(join(out, `${n.id}.png`), await sharp(png).png({ compressionLevel: 9, palette: false }).toBuffer());
  sheet.push({ name: n.id, png });
}

if (only.size === 0) {
  const credits = [...used]
    .sort()
    .map((id) => figures.get(id)!)
    .map((f) =>
      f.drawn
        ? `- ${f.id}: drawn for Portolan, CC0`
        : `- ${f.id}: "${f.title}" by ${f.author || "an unnamed author"}, ${f.license}, ${f.page}`,
    );
  writeFileSync(
    join(out, "CREDITS.md"),
    "The nations' banners are drawn by scripts/flags/build.ts from the arms in data/content/nations/; never edited by\n" +
      "hand. Their figures come from Wikimedia Commons or were drawn for Portolan. Banners that use a CC BY-SA figure\n" +
      "are shared under the same licence.\n\n" +
      credits.join("\n") +
      "\n",
  );
}

// The sheet: every banner with its id under it, 8 across.
const cols = 8;
const cw = 240;
const ch = 190;
const rows = Math.ceil(sheet.length / cols);
const comps: OverlayOptions[] = [];
for (const [i, item] of sheet.entries()) {
  const x = (i % cols) * cw;
  const y = Math.floor(i / cols) * ch;
  comps.push({ input: await sharp(item.png).resize(222, 148).png().toBuffer(), left: x + 9, top: y + 8 });
  comps.push({
    input: Buffer.from(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${cw}" height="24"><text x="9" y="17" font-size="15" font-family="sans-serif" fill="#eee">${item.name}</text></svg>`,
    ),
    left: x,
    top: y + 160,
  });
}
mkdirSync(join(root, "build/flags"), { recursive: true });
await sharp({ create: { width: cols * cw, height: rows * ch, channels: 3, background: "#3a3632" } })
  .composite(comps)
  .png()
  .toFile(join(root, "build/flags/sheet.png"));
console.log(`drew ${sheet.length} banners into godot/ui/flags/ (sheet: build/flags/sheet.png)`);
