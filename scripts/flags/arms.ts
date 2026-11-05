// Heraldry's geometry for a banner w×h: the tinctures, the field's divisions, the ordinaries, where charges go, and
// how marshalled arms split the field. The types mirror crates/content's `Arms` (its serde types are the schema).

export interface Division {
  kind: string;
  tincture: string;
  count?: number;
}
export interface Ordinary {
  kind: string;
  tincture: string;
  line?: string;
}
export interface Charge {
  charge: string;
  tincture: string;
  count?: number;
  arrangement?: string;
  at?: string;
  size?: number;
  turned?: boolean;
  angle?: number;
}
export interface Arms {
  field?: string;
  division?: Division;
  ordinaries?: Ordinary[];
  charges?: Charge[];
  parts?: { kind: string; arms: Arms[] };
  inescutcheon?: Arms;
  source?: string;
}
/** A heraldic figure: downloaded from Wikimedia Commons (url, sha256...) or drawn for Portolan (data/flags/drawn/). */
export interface Figure {
  id: string;
  drawn?: boolean;
  /** For download: the file's address, its checksum and the name it's saved as (scripts/map/download.ts). */
  name?: string;
  url?: string;
  sha256?: string;
  file?: string;
  title?: string;
  page?: string;
  author?: string;
  license?: string;
  /** The drawing's colours that take the charge's tincture, its claws and tongue's, and its outline's. */
  body?: string[];
  armed?: string[];
  outline?: string[];
  /** Colours drawn where the field should show through, and colours that vanish (a shield behind the figure). */
  ground?: string[];
  clear?: string[];
}
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
/** Where a figure goes: its centre, and the w×h it's fitted inside (keeping its shape). */
export interface Spot {
  x: number;
  y: number;
  w: number;
  h: number;
  angle?: number;
}

/** Pigments of the age: rich, a little muted, never neon. */
const TINCTURES: Record<string, string> = {
  or: "#e2ad2a",
  argent: "#f1ece1",
  gules: "#bd2430",
  azure: "#1f55a3",
  vert: "#1f7a3e",
  sable: "#1d1b1a",
  purpure: "#6c2b6e",
  tenne: "#c06a20",
  sanguine: "#8b1e2c",
};

export function tincture(name: string): string {
  const c = TINCTURES[name] ?? (name.startsWith("#") ? name : undefined);
  if (!c) throw new Error(`"${name}" isn't a tincture`);
  return c;
}

const poly = (points: number[][], fill: string): string =>
  `<polygon points="${points.map((p) => p.map((v) => v.toFixed(2)).join(",")).join(" ")}" fill="${fill}"/>`;
const rect = (x: number, y: number, w: number, h: number, fill: string): string =>
  `<rect x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${w.toFixed(2)}" height="${h.toFixed(2)}" fill="${fill}"/>`;

/** The second tincture's share of a divided field. */
export function divisionSvg(d: Division, w: number, h: number): string {
  const c = tincture(d.tincture);
  const n = d.count ?? 2;
  switch (d.kind) {
    case "per-pale":
      return rect(w / 2, 0, w / 2, h, c);
    case "per-fess":
      return rect(0, h / 2, w, h / 2, c);
    case "per-bend":
      return poly([[0, 0], [w, h], [0, h]], c);
    case "per-bend-sinister":
      return poly([[w, 0], [w, h], [0, h]], c);
    case "per-saltire":
      return poly([[0, 0], [w / 2, h / 2], [0, h]], c) + poly([[w, 0], [w / 2, h / 2], [w, h]], c);
    case "per-chevron":
      return poly([[0, h], [w / 2, h * 0.35], [w, h]], c);
    case "quarterly":
      return rect(w / 2, 0, w / 2, h / 2, c) + rect(0, h / 2, w / 2, h / 2, c);
    case "gyronny": {
      let s = "";
      const corners = [[0, 0], [w / 2, 0], [w, 0], [w, h / 2], [w, h], [w / 2, h], [0, h], [0, h / 2]];
      for (let i = 1; i < 8; i += 2) s += poly([[w / 2, h / 2], corners[i]!, corners[(i + 1) % 8]!], c);
      return s;
    }
    case "barry": {
      let s = "";
      for (let i = 1; i < n; i += 2) s += rect(0, (i * h) / n, w, h / n, c);
      return s;
    }
    case "paly": {
      let s = "";
      for (let i = 1; i < n; i += 2) s += rect((i * w) / n, 0, w / n, h, c);
      return s;
    }
    case "bendy":
    case "bendy-sinister": {
      // Bands at 45°, n across the height.
      const step = (h * 2) / n;
      let s = "";
      for (let i = -n; i < n * 3; i += 2) {
        const a = i * step;
        const pts = [[a, 0], [a + step, 0], [a + step - h * 1.0, h], [a - h * 1.0, h]].map(([x, y]) => [x! + h, y!]);
        const flipped = d.kind === "bendy" ? pts.map(([x, y]) => [w - x!, y!]) : pts;
        s += poly(flipped, c);
      }
      return s;
    }
    case "chequy": {
      const size = h / Math.max(2, Math.round((n * 2) / 3));
      let s = "";
      for (let row = 0; row * size < h; row++) {
        for (let col = 0; col * size < w; col++) if ((row + col) % 2) s += rect(col * size, row * size, size, size, c);
      }
      return s;
    }
    case "lozengy": {
      // Diamonds of the second tincture centred on a grid, touching at their points; the field shows between.
      const dx = w / n;
      const dy = dx * 1.4;
      let s = "";
      for (let row = 0; row * dy <= h + dy; row++) {
        for (let col = 0; col * dx <= w + dx; col++) {
          const x = col * dx;
          const y = row * dy;
          s += poly([[x, y - dy / 2], [x + dx / 2, y], [x, y + dy / 2], [x - dx / 2, y]], c);
        }
      }
      return s;
    }
  }
  throw new Error(`no division "${d.kind}"`);
}

/** A horizontal edge from x0 to x1 at y, drawn plain, indented, embattled or wavy; `down` says which way the teeth
 * point. Returns the points along it, left to right. */
function edge(x0: number, x1: number, y: number, line: string | undefined, depth: number, down: boolean): number[][] {
  const sign = down ? 1 : -1;
  const n = Math.max(3, Math.round((x1 - x0) / (depth * 2.2)));
  const step = (x1 - x0) / n;
  const pts: number[][] = [];
  if (!line || line === "plain" || line === "chain") return [[x0, y], [x1, y]];
  for (let i = 0; i < n; i++) {
    const a = x0 + i * step;
    if (line === "indented") pts.push([a, y], [a + step / 2, y + sign * depth]);
    else if (line === "embattled") pts.push([a, y], [a + step / 2, y], [a + step / 2, y + sign * depth], [a + step, y + sign * depth]);
    else if (line === "wavy") for (let k = 0; k < 8; k++) pts.push([a + (k * step) / 8, y + sign * depth * 0.5 * Math.sin((k / 8) * Math.PI * 2)]);
  }
  pts.push([x1, y]);
  return pts;
}

/** Links of chain along a line from (x0, y0) to (x1, y1), as Navarre's. */
function chain(x0: number, y0: number, x1: number, y1: number, width: number, c: string): string {
  const len = Math.hypot(x1 - x0, y1 - y0);
  const angle = (Math.atan2(y1 - y0, x1 - x0) * 180) / Math.PI;
  const link = width * 1.5;
  const n = Math.max(1, Math.floor(len / link));
  let s = `<g transform="translate(${x0.toFixed(2)},${y0.toFixed(2)}) rotate(${angle.toFixed(2)})" fill="none" stroke="${c}">`;
  for (let i = 0; i < n; i++) {
    const cx = (i + 0.5) * (len / n);
    s +=
      i % 2
        ? `<ellipse cx="${cx.toFixed(2)}" cy="0" rx="${(link * 0.62).toFixed(2)}" ry="${(width * 0.16).toFixed(2)}" stroke-width="${(width * 0.14).toFixed(2)}"/>`
        : `<ellipse cx="${cx.toFixed(2)}" cy="0" rx="${(link * 0.62).toFixed(2)}" ry="${(width * 0.38).toFixed(2)}" stroke-width="${(width * 0.16).toFixed(2)}"/>`;
  }
  return s + "</g>";
}

/** How wide each band is on a banner h high. */
export const BAND = {
  cross: 0.2,
  bend: 0.26,
  chief: 1 / 3,
  base: 0.26,
  bordure: 0.15,
};

export function ordinarySvg(
  o: Ordinary,
  w: number,
  h: number,
  ermineSpot: (x: number, y: number, size: number, colour: string) => string,
): string {
  const c = o.tincture === "ermine" ? "#f1ece1" : tincture(o.tincture);
  const band = h * BAND.cross;
  const deep = h * 0.06;
  if (o.line === "chain") {
    const width = h * 0.09;
    const inset = h * 0.07;
    switch (o.kind) {
      case "cross":
        return chain(inset, h / 2, w - inset, h / 2, width, c) + chain(w / 2, inset, w / 2, h - inset, width, c);
      case "saltire":
        return chain(inset, inset, w - inset, h - inset, width, c) + chain(w - inset, inset, inset, h - inset, width, c);
      case "orle":
        return (
          chain(inset, inset, w - inset, inset, width, c) +
          chain(w - inset, inset, w - inset, h - inset, width, c) +
          chain(w - inset, h - inset, inset, h - inset, width, c) +
          chain(inset, h - inset, inset, inset, width, c)
        );
    }
  }
  switch (o.kind) {
    case "cross":
      return rect(0, (h - band) / 2, w, band, c) + rect((w - band) / 2, 0, band, h, c);
    case "cross-couped": {
      const arm = h * 0.3;
      const t = h * 0.15;
      return rect(w / 2 - arm, (h - t) / 2, arm * 2, t, c) + rect((w - t) / 2, h / 2 - arm, t, arm * 2, c);
    }
    case "nordic-cross": {
      const t = h * 0.16;
      return rect(0, (h - t) / 2, w, t, c) + rect(w * 0.36 - t / 2, 0, t, h, c);
    }
    case "saltire": {
      const t = (band / 2) * Math.SQRT2 * (w / h) * 0.75;
      return poly([[0, 0], [t, 0], [w, h - t * (h / w)], [w, h], [w - t, h], [0, t * (h / w)]], c) +
        poly([[w, 0], [w, t * (h / w)], [t, h], [0, h], [0, h - t * (h / w)], [w - t, 0]], c);
    }
    case "pale":
      return rect((w - h * 0.36) / 2, 0, h * 0.36, h, c);
    case "fess": {
      const top = edge(0, w, h / 3, o.line, deep, false);
      const bottom = edge(0, w, (2 * h) / 3, o.line, deep, true).reverse();
      return poly([...top, ...bottom], c);
    }
    case "bend":
    case "bend-sinister": {
      const t = h * BAND.bend * 0.5;
      const pts = [[0, -t], [w, h - t], [w, h + t], [0, t]];
      return poly(o.kind === "bend" ? pts : pts.map(([x, y]) => [w - x!, y!]), c);
    }
    case "chevron": {
      const t = h * 0.18;
      const peak = h * 0.3;
      return poly([[0, h], [w / 2, peak], [w, h], [w, h + t], [w / 2, peak + t * 1.4], [0, h + t]].map(([x, y]) => [x!, Math.min(y!, h)]), c);
    }
    case "chief":
      return poly([[0, 0], [w, 0], ...edge(0, w, h * BAND.chief, o.line, deep, true).reverse()], c);
    case "base":
      return poly([...edge(0, w, h * (1 - BAND.base), o.line, deep, false), [w, h], [0, h]], c);
    case "bordure": {
      const t = h * BAND.bordure;
      const path = `M0 0H${w}V${h}H0Z M${t} ${t}V${h - t}H${w - t}V${t}Z`;
      let s = `<path d="${path}" fill="${c}" fill-rule="evenodd"/>`;
      if (o.tincture === "ermine") {
        for (let x = t; x < w; x += t * 2) s += ermineSpot(x, t / 2, t * 0.8, "#1d1b1a") + ermineSpot(x, h - t / 2, t * 0.8, "#1d1b1a");
      }
      return s;
    }
    case "orle": {
      const a = h * 0.1;
      const t = h * 0.045;
      return `<path d="M${a} ${a}H${w - a}V${h - a}H${a}Z M${a + t} ${a + t}V${h - a - t}H${w - a - t}V${a + t}Z" fill="${c}" fill-rule="evenodd"/>`;
    }
    case "tressure": {
      const line = h * 0.022;
      let s = "";
      for (const a of [h * 0.09, h * 0.14]) {
        s += `<rect x="${a}" y="${a}" width="${w - 2 * a}" height="${h - 2 * a}" fill="none" stroke="${c}" stroke-width="${line}"/>`;
      }
      // Fleurs-de-lis between the lines, alternately pointing out and in.
      const a = h * 0.115;
      const step = h * 0.16;
      const fleur = (x: number, y: number, rot: number) =>
        `<path transform="translate(${x.toFixed(1)},${y.toFixed(1)}) rotate(${rot}) scale(${(h * 0.0011).toFixed(4)})" fill="${c}" d="M0-30C-8-18-8-6 0 4 8-6 8-18 0-30ZM-4 6C-16 4-26-6-24-18-18-10-10-6-4 0ZM4 6C16 4 26-6 24-18 18-10 10-6 4 0ZM-14 8H14V14H-14Z"/>`;
      for (let x = a + step; x < w - a - step / 2; x += step) {
        s += fleur(x, a, 0) + fleur(x, h - a, 180);
      }
      for (let y = a + step; y < h - a - step / 2; y += step) {
        s += fleur(a, y, -90) + fleur(w - a, y, 90);
      }
      return s;
    }
    case "canton":
      return rect(0, 0, w / 3, h / 2, c);
  }
  throw new Error(`no ordinary "${o.kind}"`);
}

/** The space a charge is set in: the field less its chief, base and bordure, or one of the named places. */
export function boxOf(at: string, arms: Arms, w: number, h: number): Box {
  const has = (k: string) => (arms.ordinaries ?? []).some((o) => o.kind === k);
  const inset = has("bordure") ? h * BAND.bordure : has("orle") || has("tressure") ? h * 0.15 : 0;
  const top = inset + (has("chief") ? h * BAND.chief : 0);
  const bottom = h - inset - (has("base") ? h * BAND.base : 0);
  switch (at) {
    case "center":
      return { x: inset, y: top, w: w - 2 * inset, h: bottom - top };
    case "chief":
      return { x: inset, y: inset, w: w - 2 * inset, h: h * BAND.chief - inset };
    case "base":
      return { x: inset, y: h * (1 - BAND.base), w: w - 2 * inset, h: h * BAND.base - inset };
    case "hoist":
      return { x: inset, y: inset, w: w * 0.42 - inset, h: h - 2 * inset };
    case "fly":
      return { x: w * 0.42, y: inset, w: w * 0.58 - inset, h: h - 2 * inset };
    case "canton":
      return { x: 0, y: 0, w: w / 3, h: h / 2 };
    case "bordure":
      return { x: 0, y: 0, w, h };
  }
  throw new Error(`no place "${at}"`);
}

const ROWS: Record<string, number[]> = {
  "2-1": [2, 1],
  "1-2": [1, 2],
  "2-2": [2, 2],
  "3-2-1": [3, 2, 1],
  "2-1-2": [2, 1, 2],
};

/** Where each of a charge's figures goes in its box, and how big it is. */
export function arrange(c: Charge, box: Box, arms: Arms, w: number, h: number): Spot[] {
  const n = c.count ?? 1;
  const k = c.size ?? 1;
  const cx = box.x + box.w / 2;
  const cy = box.y + box.h / 2;
  if (c.at === "bordure") {
    // Spaced along the middle of the bordure, starting at the top-left corner.
    const t = h * BAND.bordure;
    const a = t / 2;
    const per = 2 * (w - t) + 2 * (h - t);
    const spots: Spot[] = [];
    for (let i = 0; i < n; i++) {
      let d = ((i + 0.5) / n) * per;
      let x: number;
      let y: number;
      if (d < w - t) [x, y] = [a + d, a];
      else if ((d -= w - t) < h - t) [x, y] = [w - a, a + d];
      else if ((d -= h - t) < w - t) [x, y] = [w - a - d, h - a];
      else [x, y] = [a, h - a - (d - (w - t))];
      spots.push({ x, y, w: t * 0.9 * k, h: t * 0.9 * k });
    }
    return spots;
  }
  const rows =
    ROWS[c.arrangement ?? ""] ??
    (c.arrangement === "in-fess" ? [n] : c.arrangement === "in-pale" ? Array<number>(n).fill(1) : n === 1 ? [1] : undefined);
  if (rows && c.angle !== undefined) return arrangeRows(rows, n, k, box, cx, cy).map((s) => ({ ...s, angle: c.angle! }));
  if (rows) return arrangeRows(rows, n, k, box, cx, cy);
  switch (c.arrangement) {
    case "in-bend": {
      const cell = Math.min(box.w, box.h) / n * 1.15;
      return Array.from({ length: n }, (_, i) => {
        const t = (i + 0.5) / n;
        return { x: box.x + box.w * (0.2 + 0.6 * t), y: box.y + box.h * t, w: cell * k, h: cell * k };
      });
    }
    case "in-saltire": {
      const size = Math.min(box.w, box.h) * 0.92 * k;
      return [
        { x: cx, y: cy, w: size, h: size, angle: 45 },
        { x: cx, y: cy, w: size, h: size, angle: -45 },
      ];
    }
    case "in-cross": {
      const cell = Math.min(box.w, box.h) / 3;
      return [[0, -1], [-1, 0], [0, 0], [1, 0], [0, 1]].map(([dx, dy]) => ({ x: cx + dx! * cell, y: cy + dy! * cell, w: cell * 0.86 * k, h: cell * 0.86 * k }));
    }
    case "in-orle": {
      const t = Math.min(box.w, box.h) * 0.16;
      const inner: Box = { x: box.x + t * 0.75, y: box.y + t * 0.75, w: box.w - t * 1.5, h: box.h - t * 1.5 };
      const per = 2 * (inner.w + inner.h);
      return Array.from({ length: n }, (_, i) => {
        let d = (i / n) * per;
        let x: number;
        let y: number;
        if (d < inner.w) [x, y] = [inner.x + d, inner.y];
        else if ((d -= inner.w) < inner.h) [x, y] = [inner.x + inner.w, inner.y + d];
        else if ((d -= inner.h) < inner.w) [x, y] = [inner.x + inner.w - d, inner.y + inner.h];
        else [x, y] = [inner.x, inner.y + inner.h - (d - inner.w)];
        return { x, y, w: t * k, h: t * k };
      });
    }
    case "semé": {
      const step = h / 4;
      const spots: Spot[] = [];
      for (let row = 0; row * step < box.h + step; row++) {
        for (let col = 0; col * step < box.w + step; col++) {
          spots.push({ x: box.x + col * step + (row % 2 ? step / 2 : 0), y: box.y + row * step + step / 2, w: step * 0.62 * k, h: step * 0.62 * k });
        }
      }
      return spots;
    }
  }
  throw new Error(`charge ${c.charge}: can't set ${n} ${c.arrangement ?? "(no arrangement)"}`);
}

/** Figures set in rows (top first), each in its cell: a lone figure fills most of its space; wide figures (a lion
 * passant) use a cell's width, tall ones its height. */
function arrangeRows(rows: number[], n: number, k: number, box: Box, cx: number, cy: number): Spot[] {
  const cols = Math.max(...rows);
  const across = box.w / cols;
  const down = box.h / rows.length;
  // Cells no wider than 1.6 times their height, so a row of three doesn't sprawl.
  const cw = Math.min(across, down * 1.6);
  const fill = n === 1 ? 0.84 : 0.8;
  const spots: Spot[] = [];
  rows.forEach((count, r) => {
    const y = cy + (r - (rows.length - 1) / 2) * down;
    for (let i = 0; i < count; i++) spots.push({ x: cx + (i - (count - 1) / 2) * across, y, w: cw * fill * k, h: down * fill * k });
  });
  return spots;
}

/** Each part's rectangle in marshalled arms. */
export function partRects(parts: { kind: string; arms: Arms[] }, w: number, h: number): Box[] {
  const n = parts.arms.length;
  switch (parts.kind) {
    case "per-pale":
      return parts.arms.map((_, i) => ({ x: Math.round((i * w) / n), y: 0, w: Math.round(((i + 1) * w) / n) - Math.round((i * w) / n), h }));
    case "per-fess":
      return [
        { x: 0, y: 0, w, h: Math.round(h / 2) },
        { x: 0, y: Math.round(h / 2), w, h: h - Math.round(h / 2) },
      ];
    case "quarterly": {
      const a = Math.round(w / 2);
      const b = Math.round(h / 2);
      return [
        { x: 0, y: 0, w: a, h: b },
        { x: a, y: 0, w: w - a, h: b },
        { x: 0, y: b, w: a, h: h - b },
        { x: a, y: b, w: w - a, h: h - b },
      ];
    }
  }
  throw new Error(`no parts "${parts.kind}"`);
}

/** A heater shield filling w×h. */
export function shieldPath(w: number, h: number): string {
  return `M0 0H${w}V${(h * 0.5).toFixed(1)}C${w} ${(h * 0.8).toFixed(1)} ${(w * 0.75).toFixed(1)} ${(h * 0.93).toFixed(1)} ${(w / 2).toFixed(1)} ${h}C${(w * 0.25).toFixed(1)} ${(h * 0.93).toFixed(1)} 0 ${(h * 0.8).toFixed(1)} 0 ${(h * 0.5).toFixed(1)}Z`;
}
