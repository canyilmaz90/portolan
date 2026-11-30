#!/usr/bin/env node
// Draws the seamless 1024x1024 canopy of the woods seen from above for Portolan (P-18; terrain.gdshader):
//   godot/map/art/forest/canopy_albedo.png  (RGB: neutral-calibrated multi-species leafy canopy albedo, A: broadleaf height)
//   godot/map/art/forest/canopy_data.png    (RG: packed canopy normal XY, B: multi-scale crevice AO, A: conifer height)
//
// Design: simulates a real overhead aerial photograph (300 m - 2 km altitude) of European deciduous
// (oak, chestnut, beech) and coniferous (spruce, fir, pine) woods. Rather than smooth domes/spheres,
// every crown is built from asymmetric radiating boughs carrying dozens of serrated leafy micro-tufts
// z-composited over a dark shaded forest floor, with directional micro-shadows and multi-radius AO.

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const SIZE = 1024;
const OUT_DIR = path.resolve(import.meta.dirname, "../../godot/map/art/forest");
fs.mkdirSync(OUT_DIR, { recursive: true });

// Deterministic Mulberry32 PRNG.
function makeRng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Seamless periodic value noise for fine leaf grain and bough irregularity.
function makePeriodicNoise(grid, seed) {
  const rng = makeRng(seed);
  const vals = new Float32Array(grid * grid);
  for (let i = 0; i < vals.length; i++) vals[i] = rng();
  return (x, y) => {
    const fx = ((x % grid) + grid) % grid;
    const fy = ((y % grid) + grid) % grid;
    const x0 = Math.floor(fx);
    const y0 = Math.floor(fy);
    const x1 = (x0 + 1) % grid;
    const y1 = (y0 + 1) % grid;
    const tx = fx - x0;
    const ty = fy - y0;
    const sx = tx * tx * (3 - 2 * tx);
    const sy = ty * ty * (3 - 2 * ty);
    const v00 = vals[y0 * grid + x0];
    const v10 = vals[y0 * grid + x1];
    const v01 = vals[y1 * grid + x0];
    const v11 = vals[y1 * grid + x1];
    return (v00 * (1 - sx) + v10 * sx) * (1 - sy) + (v01 * (1 - sx) + v11 * sx) * sy;
  };
}

const n32 = makePeriodicNoise(32, 101);
const n96 = makePeriodicNoise(96, 202);
const n256 = makePeriodicNoise(256, 303);

function leafNoise(px, py) {
  const u = px / SIZE;
  const v = py / SIZE;
  return (
    0.50 * n256(u * 256, v * 256) +
    0.32 * n96(u * 96, v * 96) +
    0.18 * n32(u * 32, v * 32)
  );
}

// Write RGBA8 PNG using built-in zlib.
function writePng(filePath, width, height, rgba) {
  const crcTable = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crcTable[i] = c >>> 0;
  }
  function crc32(buf) {
    let c = 0xffffffff;
    for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  }
  function chunk(type, data) {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length, 0);
    const t = Buffer.from(type, "ascii");
    const body = Buffer.concat([t, data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body), 0);
    return Buffer.concat([len, body, crc]);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = zlib.deflateSync(raw, { level: 6 });
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const png = Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
  fs.writeFileSync(filePath, png);
}

// Wrap pixel coordinate into [0, SIZE).
function wrap(i) {
  return ((i % SIZE) + SIZE) % SIZE;
}

// ============================================================================
// 1. BROADLEAF CANOPY (Oak, Chestnut, Beech mosaic)
// ============================================================================
const bHeight = new Float32Array(SIZE * SIZE);
const bR = new Float32Array(SIZE * SIZE);
const bG = new Float32Array(SIZE * SIZE);
const bB = new Float32Array(SIZE * SIZE);

// Dark mossy forest floor & shadowed leaf litter in gaps.
for (let y = 0; y < SIZE; y++) {
  for (let x = 0; x < SIZE; x++) {
    const idx = y * SIZE + x;
    const f = leafNoise(x, y);
    bHeight[idx] = 0.04 * f;
    bR[idx] = 0.14 + 0.05 * f;
    bG[idx] = 0.17 + 0.06 * f;
    bB[idx] = 0.09 + 0.03 * f;
  }
}

// Splat one irregular, serrated leafy tuft onto the toroidal height/color buffer.
function splatLeafTuft(cx, cy, rx, ry, angle, baseH, peakH, cr, cg, cb, seed) {
  const cosA = Math.cos(angle);
  const sinA = Math.sin(angle);
  const maxR = Math.ceil(Math.max(rx, ry) * 1.45);
  const ix0 = Math.floor(cx) - maxR;
  const ix1 = Math.floor(cx) + maxR;
  const iy0 = Math.floor(cy) - maxR;
  const iy1 = Math.floor(cy) + maxR;
  const invRx = 1.0 / Math.max(rx, 0.5);
  const invRy = 1.0 / Math.max(ry, 0.5);

  for (let py = iy0; py <= iy1; py++) {
    const wy = wrap(py);
    const dy = py + 0.5 - cy;
    for (let px = ix0; px <= ix1; px++) {
      const wx = wrap(px);
      const dx = px + 0.5 - cx;
      // Rotate into tuft frame.
      const lx = (dx * cosA + dy * sinA) * invRx;
      const ly = (-dx * sinA + dy * cosA) * invRy;
      const r2 = lx * lx + ly * ly;
      if (r2 > 1.75) continue;

      const r = Math.sqrt(r2);
      const ang = Math.atan2(ly, lx);
      // Scalloped serrated leaf edge: multiple harmonic lobes + fine leaf grain.
      const lobe =
        0.16 * Math.sin(ang * 3.0 + seed * 6.28) +
        0.12 * Math.sin(ang * 5.0 - seed * 11.3) +
        0.08 * Math.cos(ang * 8.0 + seed * 19.7);
      const grain = leafNoise(wx * 1.7 + seed * 37, wy * 1.7 - seed * 53);
      const edge = 0.88 + lobe + 0.34 * (grain - 0.5);
      if (r >= edge) continue;

      // Craggy leafy dome profile (flatter top with crisp micro-bumpy foliage texture, NOT a smooth sphere).
      const t = 1.0 - r / edge;
      const micro = 0.72 + 0.48 * grain;
      const dome = Math.pow(t, 0.52) * micro;
      const h = baseH + peakH * dome;

      const idx = wy * SIZE + wx;
      if (h > bHeight[idx]) {
        bHeight[idx] = h;
        // Subtle sunlit leaf-tip vs interior leaf variation (height & grain driven).
        const tip = 0.78 + 0.34 * Math.pow(t, 0.7) * (0.65 + 0.7 * grain);
        bR[idx] = cr * tip;
        bG[idx] = cg * tip;
        bB[idx] = cb * tip;
      }
    }
  }
}

// Generate Poisson-like toroidal tree placements across 3 canopy tiers.
function scatterTrees(count, minDist, rng, existing = []) {
  const pts = [...existing];
  let added = 0;
  let tries = 0;
  const minD2 = minDist * minDist;
  while (added < count && tries < count * 40) {
    tries++;
    const x = rng() * SIZE;
    const y = rng() * SIZE;
    let ok = true;
    for (let i = 0; i < pts.length; i++) {
      let dx = Math.abs(x - pts[i].x);
      let dy = Math.abs(y - pts[i].y);
      if (dx > SIZE * 0.5) dx = SIZE - dx;
      if (dy > SIZE * 0.5) dy = SIZE - dy;
      if (dx * dx + dy * dy < minD2) {
        ok = false;
        break;
      }
    }
    if (ok) {
      pts.push({ x, y });
      added++;
    }
  }
  return pts.slice(existing.length);
}

const rng = makeRng(149001);

// 3 canopy strata: dense continuous canopy closure (~88-92%) with crisp narrow shadow crevices between crowns.
const emergents = scatterTrees(68, 56, rng);
const dominants = scatterTrees(230, 32, rng, emergents.map((p) => ({ x: p.x, y: p.y })));
const understory = scatterTrees(420, 18, rng);

// Neutral-calibrated summer broadleaf species tones (in linear-ish RGB around mid olive/forest green,
// varied gently between chestnut, oak, beech, and paler ash/birch).
const SPECIES_TINTS = [
  [0.36, 0.45, 0.21], // Tuscan oak (deep olive-green)
  [0.41, 0.49, 0.22], // sweet chestnut (warmer rich green)
  [0.32, 0.44, 0.20], // Apennine beech (rich deep emerald-moss)
  [0.44, 0.50, 0.26], // sunlit hornbeam / ash (slightly paler warm green)
  [0.29, 0.39, 0.19], // dark holm-oak / shaded oak
];

function drawBroadleafCrown(tx, ty, radius, baseHeight, crownHeight, rng) {
  const sp = SPECIES_TINTS[Math.floor(rng() * SPECIES_TINTS.length)];
  const tintVar = 0.88 + 0.24 * rng();
  const cr = sp[0] * tintVar;
  const cg = sp[1] * (0.9 + 0.2 * rng());
  const cb = sp[2] * tintVar;

  // 5..9 asymmetric primary boughs radiating from crown center (irregular silhouette!).
  const boughs = 5 + Math.floor(rng() * 5);
  const startAng = rng() * Math.PI * 2;
  for (let b = 0; b < boughs; b++) {
    const ang = startAng + (b / boughs) * Math.PI * 2 + (rng() - 0.5) * 0.55;
    const reach = radius * (0.34 + 0.42 * rng());
    const bx = tx + Math.cos(ang) * reach;
    const by = ty + Math.sin(ang) * reach;
    const boughH = baseHeight + crownHeight * (0.32 + 0.40 * rng());
    const subClumps = 3 + Math.floor(rng() * 4);
    for (let s = 0; s < subClumps; s++) {
      const sa = ang + (rng() - 0.5) * 1.4;
      const sr = radius * (0.12 + 0.24 * rng());
      const sx = bx + Math.cos(sa) * sr;
      const sy = by + Math.sin(sa) * sr;
      const rx = radius * (0.19 + 0.14 * rng());
      const ry = rx * (0.72 + 0.45 * rng());
      const sh = boughH + crownHeight * (0.05 + 0.25 * rng());
      // Fine foliage sub-tufts within each bough lobe.
      splatLeafTuft(sx, sy, rx, ry, sa, sh * 0.42, sh * 0.58, cr, cg, cb, rng());
      // Add 2..3 crisp smaller leaf clusters poking up on top of the bough.
      const microCount = 2 + Math.floor(rng() * 2);
      for (let m = 0; m < microCount; m++) {
        const ma = rng() * Math.PI * 2;
        const mr = rx * (0.2 + 0.55 * rng());
        const mRad = rx * (0.42 + 0.26 * rng());
        splatLeafTuft(
          sx + Math.cos(ma) * mr,
          sy + Math.sin(ma) * mr,
          mRad,
          mRad * (0.75 + 0.35 * rng()),
          ma,
          sh * 0.52,
          sh * 0.54,
          cr * (0.94 + 0.14 * rng()),
          cg * (0.94 + 0.14 * rng()),
          cb * (0.94 + 0.14 * rng()),
          rng()
        );
      }
    }
  }
  // Crown apex: 3..5 overlapping irregular upper bough clusters (NEVER one single centered ball!).
  const tops = 3 + Math.floor(rng() * 3);
  for (let t = 0; t < tops; t++) {
    const ta = rng() * Math.PI * 2;
    const tr = radius * (0.06 + 0.24 * rng());
    const rx = radius * (0.20 + 0.14 * rng());
    const ry = rx * (0.75 + 0.4 * rng());
    const th = baseHeight + crownHeight * (0.72 + 0.28 * rng());
    splatLeafTuft(
      tx + Math.cos(ta) * tr,
      ty + Math.sin(ta) * tr,
      rx,
      ry,
      ta,
      th * 0.46,
      th * 0.54,
      cr * 1.06,
      cg * 1.07,
      cb * 1.04,
      rng()
    );
  }
}

// Draw understory first, then dominants, then emergents.
for (const p of understory) {
  drawBroadleafCrown(p.x, p.y, 20 + rng() * 16, 0.14, 0.28 + rng() * 0.16, rng);
}
for (const p of dominants) {
  drawBroadleafCrown(p.x, p.y, 32 + rng() * 20, 0.28, 0.42 + rng() * 0.20, rng);
}
for (const p of emergents) {
  drawBroadleafCrown(p.x, p.y, 44 + rng() * 24, 0.42, 0.52 + rng() * 0.22, rng);
}

// Normalize broadleaf height to [0, 1].
let maxBH = 0.001;
for (let i = 0; i < bHeight.length; i++) if (bHeight[i] > maxBH) maxBH = bHeight[i];
for (let i = 0; i < bHeight.length; i++) bHeight[i] = Math.min(1.0, bHeight[i] / maxBH);

// ============================================================================
// 2. CONIFER CANOPY HEIGHTFIELD (Starry spruce / silver fir crowns)
// ============================================================================
const cHeight = new Float32Array(SIZE * SIZE);
const rngC = makeRng(149002);
const cBig = scatterTrees(240, 32, rngC);
const cMid = scatterTrees(420, 20, rngC);
const cSmall = scatterTrees(480, 13, rngC);

function splatConiferCrown(cx, cy, radius, maxH, rng) {
  const maxR = Math.ceil(radius * 1.25);
  const ix0 = Math.floor(cx) - maxR;
  const ix1 = Math.floor(cx) + maxR;
  const iy0 = Math.floor(cy) - maxR;
  const iy1 = Math.floor(cy) + maxR;
  const branches = 6 + Math.floor(rng() * 4); // 6..9 radiating whorl arms
  const phase1 = rng() * Math.PI * 2;
  const phase2 = rng() * Math.PI * 2;
  const asym = 0.15 * (rng() - 0.5);

  for (let py = iy0; py <= iy1; py++) {
    const wy = wrap(py);
    const dy = py + 0.5 - cy;
    for (let px = ix0; px <= ix1; px++) {
      const wx = wrap(px);
      const dx = px + 0.5 - cx;
      const r = Math.hypot(dx, dy);
      if (r > radius * 1.22) continue;

      const ang = Math.atan2(dy, dx);
      // Starry tiered whorl profile: jagged projecting boughs with deep clefts between arms.
      const star1 = 0.5 + 0.5 * Math.cos(ang * branches + phase1);
      const star2 = 0.5 + 0.5 * Math.cos(ang * (branches + 3) + phase2);
      const grain = leafNoise(wx * 2.3 + phase1 * 19, wy * 2.3 - phase2 * 23);
      const edge = radius * (0.58 + 0.34 * Math.pow(star1, 1.3) + 0.16 * star2 + asym * Math.cos(ang) + 0.18 * (grain - 0.5));
      if (r >= edge) continue;

      // Sharp conical spire profile with tiered needle ledges.
      const t = 1.0 - r / edge;
      const spire = Math.pow(t, 1.15);
      const tier = 0.85 + 0.25 * Math.sin(t * 14.0 + star1 * 2.0) * (1.0 - t * 0.6);
      const h = maxH * spire * tier * (0.82 + 0.36 * grain);

      const idx = wy * SIZE + wx;
      if (h > cHeight[idx]) cHeight[idx] = h;
    }
  }
}

for (const p of cSmall) splatConiferCrown(p.x, p.y, 16 + rngC() * 11, 0.40 + rngC() * 0.22, rngC);
for (const p of cMid) splatConiferCrown(p.x, p.y, 24 + rngC() * 15, 0.60 + rngC() * 0.24, rngC);
for (const p of cBig) splatConiferCrown(p.x, p.y, 34 + rngC() * 17, 0.80 + rngC() * 0.20, rngC);

let maxCH = 0.001;
for (let i = 0; i < cHeight.length; i++) if (cHeight[i] > maxCH) maxCH = cHeight[i];
for (let i = 0; i < cHeight.length; i++) cHeight[i] = Math.min(1.0, cHeight[i] / maxCH);

// ============================================================================
// 3. MULTI-SCALE AMBIENT OCCLUSION & DIRECTIONAL MICRO-SHADOWS + NORMALS
// ============================================================================
// Fast separable box-blur on toroidal float buffer to compute neighborhood mean height at multiple radii.
function boxBlurToroidal(src, radius) {
  const tmp = new Float32Array(SIZE * SIZE);
  const dst = new Float32Array(SIZE * SIZE);
  const inv = 1.0 / (2 * radius + 1);
  // Horizontal
  for (let y = 0; y < SIZE; y++) {
    const row = y * SIZE;
    let sum = 0;
    for (let k = -radius; k <= radius; k++) sum += src[row + wrap(k)];
    for (let x = 0; x < SIZE; x++) {
      tmp[row + x] = sum * inv;
      sum += src[row + wrap(x + radius + 1)] - src[row + wrap(x - radius)];
    }
  }
  // Vertical
  for (let x = 0; x < SIZE; x++) {
    let sum = 0;
    for (let k = -radius; k <= radius; k++) sum += tmp[wrap(k) * SIZE + x];
    for (let y = 0; y < SIZE; y++) {
      dst[y * SIZE + x] = sum * inv;
      sum += tmp[wrap(y + radius + 1) * SIZE + x] - tmp[wrap(y - radius) * SIZE + x];
    }
  }
  return dst;
}

const blur4 = boxBlurToroidal(bHeight, 4);
const blur14 = boxBlurToroidal(bHeight, 14);
const blur34 = boxBlurToroidal(bHeight, 34);

// Directional soft shadow from NW sun (-0.55, 0.68, -0.48) -> march NW in texture space.
// This bakes subtle micro-occlusion on the SE side of tall emergent crowns!
const sunDirX = -0.753;
const sunDirY = -0.658;

const albedoPng = Buffer.alloc(SIZE * SIZE * 4);
const dataPng = Buffer.alloc(SIZE * SIZE * 4);

function clamp01(v) {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}
function toByte(v) {
  return Math.round(clamp01(v) * 255);
}

for (let y = 0; y < SIZE; y++) {
  const ym1 = wrap(y - 1) * SIZE;
  const y0 = y * SIZE;
  const yp1 = wrap(y + 1) * SIZE;
  const ym2 = wrap(y - 2) * SIZE;
  const yp2 = wrap(y + 2) * SIZE;

  for (let x = 0; x < SIZE; x++) {
    const idx = y0 + x;
    const h = bHeight[idx];

    // Multi-scale crevice AO: deep shadows where height is below surrounding crowns.
    const occSmall = Math.max(0, blur4[idx] - h);
    const occMid = Math.max(0, blur14[idx] - h);
    const occWide = Math.max(0, blur34[idx] - h);
    let ao = 1.0 - (1.45 * occSmall + 1.85 * occMid + 1.25 * occWide);
    // Floor depth darkening: low heights near 0 are deep forest understory.
    ao *= 0.24 + 0.76 * Math.pow(h, 0.65);

    // 4-tap directional sun horizon test for crisp crown-to-crown crevice shading.
    let shadow = 0.0;
    for (let s = 1; s <= 4; s++) {
      const dist = s * 4.5;
      const sx = wrap(Math.round(x + sunDirX * dist));
      const sy = wrap(Math.round(y + sunDirY * dist));
      const blocker = bHeight[sy * SIZE + sx] - h - s * 0.065;
      if (blocker > shadow) shadow = blocker;
    }
    ao *= 1.0 - 0.55 * clamp01(shadow * 2.8);
    ao = clamp01(ao);

    // Multi-scale Sobel normal from broadleaf heightfield (blending fine leaf & macro bough slopes).
    const xm1 = wrap(x - 1);
    const xp1 = wrap(x + 1);
    const xm2 = wrap(x - 2);
    const xp2 = wrap(x + 2);
    const gx1 =
      (bHeight[ym1 + xp1] + 2 * bHeight[y0 + xp1] + bHeight[yp1 + xp1]) -
      (bHeight[ym1 + xm1] + 2 * bHeight[y0 + xm1] + bHeight[yp1 + xm1]);
    const gy1 =
      (bHeight[yp1 + xm1] + 2 * bHeight[yp1 + x] + bHeight[yp1 + xp1]) -
      (bHeight[ym1 + xm1] + 2 * bHeight[ym1 + x] + bHeight[ym1 + xp1]);
    const gx2 = bHeight[y0 + xp2] - bHeight[y0 + xm2];
    const gy2 = bHeight[yp2 + x] - bHeight[ym2 + x];
    const gx = -(gx1 * 0.95 + gx2 * 1.15);
    const gy = -(gy1 * 0.95 + gy2 * 1.15);
    const nz = 0.52;
    const invLen = 1.0 / Math.hypot(gx, gy, nz);
    const nx = gx * invLen;
    const ny = gy * invLen;

    // Bake gentle leaf-grain richness into albedo (gamma-encoded sRGB for Godot source_color).
    const grain = 0.90 + 0.20 * leafNoise(x * 2.1, y * 2.1);
    const linR = clamp01(bR[idx] * grain);
    const linG = clamp01(bG[idx] * grain);
    const linB = clamp01(bB[idx] * grain);

    const p = idx * 4;
    // sRGB encode RGB for canopy_albedo.png (source_color).
    albedoPng[p] = toByte(Math.pow(linR, 1 / 2.2));
    albedoPng[p + 1] = toByte(Math.pow(linG, 1 / 2.2));
    albedoPng[p + 2] = toByte(Math.pow(linB, 1 / 2.2));
    albedoPng[p + 3] = toByte(h);

    // Linear data map: RG = normal XY, B = AO, A = conifer height.
    dataPng[p] = toByte(0.5 + 0.5 * nx);
    dataPng[p + 1] = toByte(0.5 + 0.5 * ny);
    dataPng[p + 2] = toByte(ao);
    dataPng[p + 3] = toByte(cHeight[idx]);
  }
}

const albedoPath = path.join(OUT_DIR, "canopy_albedo.png");
const dataPath = path.join(OUT_DIR, "canopy_data.png");
writePng(albedoPath, SIZE, SIZE, albedoPng);
writePng(dataPath, SIZE, SIZE, dataPng);
console.log("Wrote:", albedoPath, dataPath);
