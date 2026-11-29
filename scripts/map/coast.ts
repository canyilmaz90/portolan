// Smooth evaluation of the signed coast field (coast.r8.zst): positive on land, negative on water, in map pixels.
// Shared math with godot/map/coast.gdshaderinc and crates/mapmesh/src/coast.rs: C1 Catmull-Rom cubic interpolation
// (exact at every texel center so small islands, tiny lakes and narrow straits never shrink or pinch off) plus
// deterministic, topology-safe coastal wandering so every coast and lake shore curves organically without polygon
// facets or ruled edges.

const smoothstep = (a: number, b: number, v: number): number => {
  const t = Math.max(0, Math.min(1, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** Deterministic 32-bit integer hash in [0, 1), wrapping x at `period`. Matches coast.gdshaderinc and coast.rs. */
export function coastHash(cx: number, cy: number, period: number): number {
  const wx = ((cx % period) + period) % period;
  const wy = (cy + 65536) | 0;
  const qx = Math.imul(wx, 1597334673) >>> 0;
  const qy = Math.imul(wy, 3812015801) >>> 0;
  const n = Math.imul((qx ^ qy) | 0, 1597334673) >>> 0;
  return (n >>> 8) / 16777216;
}

/** C2 quintic value noise in [-1, 1], wrapping seamlessly in x at `period`. */
export function coastVnoise(px: number, py: number, period: number): number {
  const ix = Math.floor(px);
  const iy = Math.floor(py);
  const fx = px - ix;
  const fy = py - iy;
  const ux = fx * fx * fx * (fx * (fx * 6 - 15) + 10);
  const uy = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
  const a = coastHash(ix, iy, period);
  const b = coastHash(ix + 1, iy, period);
  const c = coastHash(ix, iy + 1, period);
  const d = coastHash(ix + 1, iy + 1, period);
  const top = a + (b - a) * ux;
  const bot = c + (d - c) * ux;
  return 2 * (top + (bot - top) * uy) - 1;
}

/** Multi-octave organic shore displacement in map pixels (max magnitude ~0.091 map px). */
export function coastWander(x: number, y: number, mapWidth = 8192): number {
  const wx = ((x % mapWidth) + mapWidth) % mapWidth;
  const p1 = Math.max(1, Math.round(mapWidth * 0.75));
  const p2 = Math.max(1, Math.round(mapWidth * 2.0));
  const p3 = Math.max(1, Math.round(mapWidth * 5.0));
  return (
    0.055 * coastVnoise(wx * 0.75, y * 0.75, p1) +
    0.025 * coastVnoise(wx * 2.0 + 31.7, y * 2.0 + 17.3, p2) +
    0.011 * coastVnoise(wx * 5.0 + 11.3, y * 5.0 + 47.9, p3)
  );
}

/** Smooth signed distance field reader over a quantized R8 coast grid (map pixels, positive on land). */
export class CoastGrid {
  readonly bytes: Uint8Array;
  readonly width: number;
  readonly height: number;
  readonly mapWidth: number;
  readonly mapHeight: number;
  readonly zero: number;
  readonly steps: number;
  readonly detailX: number;
  readonly detailY: number;

  constructor(
    bytes: Uint8Array,
    width: number,
    height: number,
    mapWidth: number,
    mapHeight: number,
    zero: number,
    steps: number,
  ) {
    if (bytes.length !== width * height) {
      throw new Error(`coast: ${bytes.length} bytes, expected ${width}x${height} (${width * height})`);
    }
    this.bytes = bytes;
    this.width = width;
    this.height = height;
    this.mapWidth = mapWidth;
    this.mapHeight = mapHeight;
    this.zero = zero;
    this.steps = steps;
    this.detailX = width / mapWidth;
    this.detailY = height / mapHeight;
  }

  /** Value at integer coast texel (cx, cy), wrapping x and clamping y. */
  texel(cx: number, cy: number): number {
    const x = ((cx % this.width) + this.width) % this.width;
    const y = cy < 0 ? 0 : cy >= this.height ? this.height - 1 : cy;
    return (this.bytes[y * this.width + x]! - this.zero) / this.steps;
  }

  /** Bilinear signed distance at map-pixel coordinate (x, y). */
  linear(x: number, y: number): number {
    const fx = x * this.detailX - 0.5;
    const fy = Math.max(0, Math.min(this.height - 1, y * this.detailY - 0.5));
    const x0 = Math.floor(fx);
    const y0 = Math.floor(fy);
    const tx = fx - x0;
    const ty = fy - y0;
    const top = this.texel(x0, y0) * (1 - tx) + this.texel(x0 + 1, y0) * tx;
    const bot = this.texel(x0, y0 + 1) * (1 - tx) + this.texel(x0 + 1, y0 + 1) * tx;
    return top * (1 - ty) + bot * ty;
  }

  /** C1 Catmull-Rom cubic signed distance at map-pixel coordinate (x, y). */
  catmull(x: number, y: number): number {
    const px = x * this.detailX - 0.5;
    const py = Math.max(0, Math.min(this.height - 1, y * this.detailY - 0.5));
    const ix = Math.floor(px);
    const iy = Math.floor(py);
    const fx = px - ix;
    const fy = py - iy;
    const fx2 = fx * fx;
    const fx3 = fx2 * fx;
    const wx0 = -0.5 * fx + fx2 - 0.5 * fx3;
    const wx1 = 1.0 - 2.5 * fx2 + 1.5 * fx3;
    const wx2 = 0.5 * fx + 2.0 * fx2 - 1.5 * fx3;
    const wx3 = -0.5 * fx2 + 0.5 * fx3;
    const fy2 = fy * fy;
    const fy3 = fy2 * fy;
    const wy0 = -0.5 * fy + fy2 - 0.5 * fy3;
    const wy1 = 1.0 - 2.5 * fy2 + 1.5 * fy3;
    const wy2 = 0.5 * fy + 2.0 * fy2 - 1.5 * fy3;
    const wy3 = -0.5 * fy2 + 0.5 * fy3;
    const wy = [wy0, wy1, wy2, wy3];
    let sum = 0;
    for (let j = 0; j < 4; j++) {
      const cy = iy - 1 + j;
      const row =
        wx0 * this.texel(ix - 1, cy) +
        wx1 * this.texel(ix, cy) +
        wx2 * this.texel(ix + 1, cy) +
        wx3 * this.texel(ix + 2, cy);
      sum += wy[j]! * row;
    }
    return sum;
  }

  /**
   * Smooth signed distance to the shore in map pixels (positive on land).
   * Matches coast.gdshaderinc's `coast_signed` at footprint = 0 and crates/mapmesh/src/coast.rs.
   */
  signed(x: number, y: number): number {
    const d = this.linear(x, y);
    const nearShore = 1 - smoothstep(1.0, 1.5, Math.abs(d));
    if (nearShore <= 0.001) return d;
    let ds = this.catmull(x, y);
    const gx = this.linear(x + 0.5, y) - this.linear(x - 0.5, y);
    const gy = this.linear(x, y + 0.5) - this.linear(x, y - 0.5);
    const safety = smoothstep(0.35, 0.85, Math.hypot(gx, gy));
    const band = 1 - smoothstep(0.45, 1.1, Math.abs(ds));
    ds += coastWander(x, y, this.mapWidth) * safety * band;
    return d + (ds - d) * nearShore;
  }
}
