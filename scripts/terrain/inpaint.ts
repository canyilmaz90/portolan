// Coarse-to-fine harmonic inpainting for masking modern cities out of the Blue Marble ground color.

/** Pixel is excluded from both sampling and inpainting (e.g. water: acts as a Neumann boundary). */
export const INPAINT_SKIP = 0;
/** Pixel is masked and will be filled by inpainting from valid surroundings. */
export const INPAINT_FILL = 1;
/** Minimum tag value for valid source pixels (2..255 encodes relative source weight). */
export const INPAINT_VALID = 2;

/** Built-up share (0..255) above which a source cell is masked as urban (~15%). */
export const URBAN_MASK = 38;

/**
 * Relative source weight (2..255) for an unmasked land cell: favors cropland and open ground over dense forest
 * and bare desert/rock so valley and coastal cities fill from surrounding farmland rather than adjacent hills or
 * dunes, while still falling back to forest or desert where no farmland is nearby.
 */
export function landSourceWeight(trees: number, crops: number, bare: number): number {
  const open = Math.max(0.15, 1 - 0.85 * Math.max(trees, bare) / 255);
  const w = open * (0.5 + (0.5 * crops) / 255);
  return Math.max(INPAINT_VALID, Math.min(255, Math.round(w * 255)));
}

interface Level {
  w: number;
  h: number;
  rgb: Uint8Array | Float32Array;
  tag: Uint8Array | Float32Array;
  isU8: boolean;
}

/**
 * Inpaint pixels tagged `INPAINT_FILL` in an equirectangular RGB image (east-west wrapping) from valid pixels
 * (`tag >= INPAINT_VALID`), ignoring `INPAINT_SKIP` pixels. Mutates `rgb` in place only at `INPAINT_FILL` pixels.
 */
export function inpaintGrid(rgb: Uint8Array, tag: Uint8Array, width: number, height: number): void {
  let hasFill = false;
  let hasValid = false;
  for (let i = 0; i < tag.length; i++) {
    const t = tag[i]!;
    if (t === INPAINT_FILL) hasFill = true;
    else if (t >= INPAINT_VALID) hasValid = true;
    if (hasFill && hasValid) break;
  }
  if (!hasFill || !hasValid) return;

  const levels: Level[] = [{ w: width, h: height, rgb, tag, isU8: true }];
  while (levels[levels.length - 1]!.w > 4 || levels[levels.length - 1]!.h > 4) {
    levels.push(coarsen(levels[levels.length - 1]!));
  }

  fillCoarsest(levels[levels.length - 1]!);

  for (let l = levels.length - 2; l >= 0; l--) {
    const cur = levels[l]!;
    const par = levels[l + 1]!;
    const masked = prolong(cur, par);
    // Free coarse level immediately after prolongation to keep peak memory low on full-world grids.
    levels[l + 1] = undefined!;
    relax(cur, masked, l === 0 ? 8 : l === 1 ? 6 : 16);
  }
}

function coarsen(cur: Level): Level {
  const nw = Math.max(1, Math.ceil(cur.w / 2));
  const nh = Math.max(1, Math.ceil(cur.h / 2));
  const nrgb = new Float32Array(nw * nh * 3);
  const nwt = new Float32Array(nw * nh);
  for (let y = 0; y < nh; y++) {
    for (let x = 0; x < nw; x++) {
      let [sr, sg, sb, sw] = [0, 0, 0, 0];
      for (let dy = 0; dy < 2; dy++) {
        const sy = 2 * y + dy;
        if (sy >= cur.h) continue;
        for (let dx = 0; dx < 2; dx++) {
          const sx = (2 * x + dx) % cur.w;
          const si = sy * cur.w + sx;
          const wt = cur.isU8 ? (cur.tag[si]! >= INPAINT_VALID ? cur.tag[si]! : 0) : cur.tag[si]!;
          if (wt > 0) {
            sr += wt * cur.rgb[3 * si]!;
            sg += wt * cur.rgb[3 * si + 1]!;
            sb += wt * cur.rgb[3 * si + 2]!;
            sw += wt;
          }
        }
      }
      if (sw > 0) {
        const di = y * nw + x;
        nrgb[3 * di] = sr / sw;
        nrgb[3 * di + 1] = sg / sw;
        nrgb[3 * di + 2] = sb / sw;
        nwt[di] = sw;
      }
    }
  }
  return { w: nw, h: nh, rgb: nrgb, tag: nwt, isU8: false };
}

function fillCoarsest(coarsest: Level): void {
  if (coarsest.isU8) return;
  let [sr, sg, sb, sw] = [0, 0, 0, 0];
  for (let i = 0; i < coarsest.w * coarsest.h; i++) {
    const wt = coarsest.tag[i]!;
    if (wt > 0) {
      sr += wt * coarsest.rgb[3 * i]!;
      sg += wt * coarsest.rgb[3 * i + 1]!;
      sb += wt * coarsest.rgb[3 * i + 2]!;
      sw += wt;
    }
  }
  const [mr, mg, mb] = sw > 0 ? [sr / sw, sg / sw, sb / sw] : [0, 0, 0];
  for (let i = 0; i < coarsest.w * coarsest.h; i++) {
    if (coarsest.tag[i]! === 0) {
      coarsest.rgb[3 * i] = mr;
      coarsest.rgb[3 * i + 1] = mg;
      coarsest.rgb[3 * i + 2] = mb;
      coarsest.tag[i] = 1;
    }
  }
  relax(coarsest, allEmptyIndices(coarsest), 8);
}

function allEmptyIndices(level: Level): Int32Array {
  const out = new Int32Array(level.w * level.h);
  for (let i = 0; i < out.length; i++) out[i] = i;
  return out;
}

function prolong(cur: Level, par: Level): Int32Array {
  const [cw, ch, pw, ph] = [cur.w, cur.h, par.w, par.h];
  let count = 0;
  for (let i = 0; i < cw * ch; i++) {
    if (cur.isU8 ? cur.tag[i]! === INPAINT_FILL : cur.tag[i]! === 0) count++;
  }
  const masked = new Int32Array(count);
  let k = 0;
  for (let y = 0; y < ch; y++) {
    const fy = (y + 0.5) * 0.5 - 0.5;
    const y0 = Math.max(0, Math.floor(fy));
    const y1 = Math.min(ph - 1, y0 + 1);
    const ty = Math.max(0, Math.min(1, fy - y0));
    for (let x = 0; x < cw; x++) {
      const di = y * cw + x;
      const fill = cur.isU8 ? cur.tag[di]! === INPAINT_FILL : cur.tag[di]! === 0;
      if (!fill) continue;
      masked[k++] = di;
      const fx = (x + 0.5) * 0.5 - 0.5;
      const fxFloor = Math.floor(fx);
      const x0 = ((fxFloor % pw) + pw) % pw;
      const x1 = (x0 + 1) % pw;
      const tx = fx - fxFloor;
      const [i00, i10, i01, i11] = [y0 * pw + x0, y0 * pw + x1, y1 * pw + x0, y1 * pw + x1];
      for (let c = 0; c < 3; c++) {
        const top = par.rgb[3 * i00 + c]! * (1 - tx) + par.rgb[3 * i10 + c]! * tx;
        const bot = par.rgb[3 * i01 + c]! * (1 - tx) + par.rgb[3 * i11 + c]! * tx;
        const v = top * (1 - ty) + bot * ty;
        cur.rgb[3 * di + c] = cur.isU8 ? Math.round(v) : v;
      }
    }
  }
  return masked;
}

function relax(cur: Level, masked: Int32Array, iterations: number): void {
  const [cw, ch, isU8, rgb, tag] = [cur.w, cur.h, cur.isU8, cur.rgb, cur.tag];
  for (let it = 0; it < iterations; it++) {
    for (let k = 0; k < masked.length; k++) {
      const i = masked[k]!;
      const x = i % cw;
      const y = (i / cw) | 0;
      const xm = (x + cw - 1) % cw;
      const xp = (x + 1) % cw;
      let [sr, sg, sb, sw] = [0, 0, 0, 0];
      const add = (ni: number) => {
        let nw: number;
        if (isU8) {
          const t = tag[ni]!;
          if (t === INPAINT_SKIP) return;
          nw = t === INPAINT_FILL ? 1 : Math.max(0.25, t / 255);
        } else {
          const t = tag[ni]!;
          nw = t > 0 ? Math.max(0.25, Math.min(1, t / 255)) : 1;
        }
        sr += nw * rgb[3 * ni]!;
        sg += nw * rgb[3 * ni + 1]!;
        sb += nw * rgb[3 * ni + 2]!;
        sw += nw;
      };
      add(y * cw + xm);
      add(y * cw + xp);
      if (y > 0) add((y - 1) * cw + x);
      if (y + 1 < ch) add((y + 1) * cw + x);
      if (sw > 0) {
        if (isU8) {
          rgb[3 * i] = Math.round(sr / sw);
          rgb[3 * i + 1] = Math.round(sg / sw);
          rgb[3 * i + 2] = Math.round(sb / sw);
        } else {
          rgb[3 * i] = sr / sw;
          rgb[3 * i + 1] = sg / sw;
          rgb[3 * i + 2] = sb / sw;
        }
      }
    }
  }
}
