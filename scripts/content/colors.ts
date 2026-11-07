// Nations' map colors, kept apart where they meet. The political map washes each holder's color over the portolan
// chart's vellum (godot/map/fill.gdshader), which brings colors closer; this picks, nation by nation from the largest,
// a color near its own that stays far enough, as the map shows it, from every neighbor already settled. The largest
// keep theirs; a small nation pressed between look-alikes moves the least it can.
//   node scripts/content/colors.ts           report the closest neighbors
//   node scripts/content/colors.ts --write   rewrite the nations' colors

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CONTENT_DIR } from "../map/paths.ts";
import { contentOf, readContentFiles } from "./load.ts";

export type Vec3 = [number, number, number];

/** As fill.gdshader draws a holder: its color washed over the vellum, a subject's first paled; mixed in linear light. */
export const VELLUM: Vec3 = [0.92, 0.86, 0.72];
export const SUBJECT_PALE: Vec3 = [0.93, 0.91, 0.86];
export const SUBJECT_MIX = 0.42;
export const WASH = 0.6;
/** The least OKLab distance two neighbors may show at. */
export const APART = 0.075;


const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c: number) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
const mix = (a: Vec3, b: Vec3, t: number): Vec3 => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const each = (v: Vec3, f: (x: number) => number): Vec3 => [f(v[0]), f(v[1]), f(v[2])];

export function hexToRgb(hex: string): Vec3 {
  const n = Number.parseInt(hex.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export function rgbToHex(rgb: Vec3): string {
  return `#${rgb.map((c) => Math.round(Math.min(1, Math.max(0, c)) * 255).toString(16).padStart(2, "0")).join("")}`;
}

/** Linear sRGB to OKLab. */
export function oklab(lin: Vec3): Vec3 {
  const [r, g, b] = lin;
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

/** OKLab to linear sRGB. */
export function fromOklab([L, a, b]: Vec3): Vec3 {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077118913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

const distance = (a: Vec3, b: Vec3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** A holder's color as the political map shows it, in OKLab. */
export function shown(hex: string, subject: boolean): Vec3 {
  let lin = each(hexToRgb(hex), toLinear);
  if (subject) lin = mix(lin, each(SUBJECT_PALE, toLinear), SUBJECT_MIX);
  return oklab(mix(each(VELLUM, toLinear), lin, WASH));
}

/** Colors near `hex` to try, nearest first: its hue turned, lighter or darker, more or less saturated. */
export function candidates(hex: string): string[] {
  const [L, a, b] = oklab(each(hexToRgb(hex), toLinear));
  const C = Math.hypot(a, b);
  const h = Math.atan2(b, a);
  const out: { hex: string; d: number }[] = [];
  for (let dh = -180; dh < 180; dh += 15) {
    for (const dL of [0, -0.06, 0.06, -0.12, 0.12, -0.18, 0.18, -0.24]) {
      for (const c of [C, Math.max(C, 0.1), Math.max(C, 0.15), Math.max(C, 0.2), C * 0.6]) {
        const hue = h + (dh * Math.PI) / 180;
        // Within the map's palette: neither washed out nor glaring, nor too dark under the names.
        const lab: Vec3 = [Math.min(0.78, Math.max(0.42, L + dL)), Math.min(c, 0.17) * Math.cos(hue), Math.min(c, 0.17) * Math.sin(hue)];
        const lin = fromOklab(lab);
        if (lin.some((x) => x < -1e-4 || x > 1 + 1e-4)) continue;
        const rgb = each(lin, (x) => toSrgb(Math.min(1, Math.max(0, x))));
        out.push({ hex: rgbToHex(rgb), d: distance(lab, [L, a, b]) });
      }
    }
  }
  return out.sort((x, y) => x.d - y.d).map((x) => x.hex);
}

export interface Holder {
  id: string;
  color: string;
  subject: boolean;
  /** How many counties it holds: the larger settle first. */
  size: number;
}

/**
 * New colors for holders whose shown color comes closer than APART to a neighbor's (neighbors: pairs of ids), the
 * largest settled first. Returns only the colors that change.
 */
export function separate(holders: Holder[], neighbors: [string, string][]): Record<string, string> {
  const byId = new Map(holders.map((h) => [h.id, h]));
  const around = new Map<string, Set<string>>();
  for (const [a, b] of neighbors) {
    if (a === b || !byId.has(a) || !byId.has(b)) continue;
    for (const [x, y] of [[a, b], [b, a]] as const) {
      if (!around.has(x)) around.set(x, new Set());
      around.get(x)!.add(y);
    }
  }
  const settled = new Map<string, Vec3>();
  const changed: Record<string, string> = {};
  const order = [...holders].sort((x, y) => y.size - x.size || x.id.localeCompare(y.id));
  for (const holder of order) {
    const others = [...(around.get(holder.id) ?? [])].filter((id) => settled.has(id)).map((id) => settled.get(id)!);
    const nearest = (hex: string) => Math.min(Infinity, ...others.map((o) => distance(shown(hex, holder.subject), o)));
    let best = holder.color;
    if (nearest(best) < APART) {
      // The nearest candidate far enough from all; failing that, the one furthest from its nearest neighbor.
      let bestGap = nearest(best);
      for (const hex of candidates(holder.color)) {
        const gap = nearest(hex);
        if (gap >= APART) {
          best = hex;
          break;
        }
        if (gap > bestGap + 1e-3) {
          best = hex;
          bestGap = gap;
        }
      }
    }
    if (best !== holder.color) changed[holder.id] = best;
    settled.set(holder.id, shown(best, holder.subject));
  }
  // Then a few rounds over those still too close, each now weighed against all its neighbors, the smaller moving.
  const current = (id: string) => changed[id] ?? byId.get(id)!.color;
  for (let round = 0; round < 4; round++) {
    let moved = false;
    for (const holder of [...order].reverse()) {
      const others = [...(around.get(holder.id) ?? [])].map((id) => settled.get(id)!);
      const nearest = (hex: string) => Math.min(Infinity, ...others.map((o) => distance(shown(hex, holder.subject), o)));
      let best = current(holder.id);
      let bestGap = nearest(best);
      if (bestGap >= APART) continue;
      for (const hex of candidates(holder.color)) {
        const gap = nearest(hex);
        if (gap > bestGap + 1e-3) {
          best = hex;
          bestGap = gap;
          if (gap >= APART) break;
        }
      }
      if (best !== current(holder.id)) {
        changed[holder.id] = best;
        settled.set(holder.id, shown(best, holder.subject));
        moved = true;
      }
    }
    if (!moved) break;
  }
  for (const holder of holders) if (changed[holder.id] === holder.color) delete changed[holder.id];
  return changed;
}

function main(): void {
  const content = contentOf(readContentFiles());
  const size = new Map<string, number>();
  const holderOf = new Map<string, string>();
  for (const province of Object.values(content.provinces)) {
    if (!province.holder) continue;
    for (const county of province.counties) holderOf.set(county.id, province.holder);
    size.set(province.holder, (size.get(province.holder) ?? 0) + province.counties.length);
  }
  const links = (JSON.parse(readFileSync(join(CONTENT_DIR, "links.json"), "utf8")) as { links: [string, string, number][] }).links;
  const neighbors = new Map<string, [string, string]>();
  for (const [a, b] of links) {
    const [x, y] = [holderOf.get(a), holderOf.get(b)];
    if (x && y && x !== y) neighbors.set([x, y].sort().join(" "), [x, y].sort() as [string, string]);
  }
  const holders = Object.values(content.nations).map((n) => ({ id: n.id, color: n.color, subject: !!n.overlord, size: size.get(n.id) ?? 0 }));
  const color = new Map(holders.map((h) => [h.id, h]));
  const gap = ([a, b]: [string, string], colors: Record<string, string>) =>
    distance(shown(colors[a] ?? color.get(a)!.color, color.get(a)!.subject), shown(colors[b] ?? color.get(b)!.color, color.get(b)!.subject));
  const pairs = [...neighbors.values()];
  const closeBefore = pairs.filter((p) => gap(p, {}) < APART);
  const changed = separate(holders, pairs);
  const closeAfter = pairs.filter((p) => gap(p, changed) < APART);
  console.log(`${pairs.length} neighboring pairs; ${closeBefore.length} closer than ${APART} as shown, ${closeAfter.length} after ${Object.keys(changed).length} new colors`);
  for (const p of closeAfter) console.log(`  still close: ${p.join(" / ")} (${gap(p, changed).toFixed(3)})`);
  for (const [id, hex] of Object.entries(changed)) console.log(`  ${id}: ${color.get(id)!.color} -> ${hex}`);
  if (process.argv.includes("--write")) {
    for (const [id, hex] of Object.entries(changed)) {
      const path = join(CONTENT_DIR, "nations", `${id}.json`);
      const text = readFileSync(path, "utf8");
      writeFileSync(path, text.replace(/"color": "#[0-9a-fA-F]{6}"/, `"color": "${hex}"`));
    }
  }
}

if (import.meta.main) main();
