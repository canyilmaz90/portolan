#!/usr/bin/env node
// Generates 1024x1024 hemi-octahedral 3D tree impostor atlases for Portolan (P-18, Candidate C):
//   godot/map/art/forest/trees_albedo.png  (4 species x 4x4 hemi-octahedral views, sRGB RGBA)
//   godot/map/art/forest/trees_normal.png  (linear RGBA: RGB = object-space normal, A = crown AO * height)
//   godot/map/art/forest/trees_winter.png  (4 species x 4x4 views: bare branched silhouettes for broadleaf, evergreen for conifers/holm oak)
//
// Layout: 2x2 species grid (each species 512x512), subdivided into 4x4 hemi-octahedral view cells (128x128 each).
//   (0, 0) Tuscan Oak / Chestnut (deciduous, wide spreading gnarled boughs + irregular leafy clusters)
//   (1, 0) Apennine Beech (deciduous, tall undulating feathery multi-lobed crown)
//   (0, 1) Mediterranean Holm Oak / Evergreen Pine (evergreen, dense dark irregular multi-clump crown — no umbrellas)
//   (1, 1) Alpine/Apennine Spruce / Silver Fir (evergreen, dark tiered jagged spire whorls)

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const CELL = 128;
const GRID = 4; // 4x4 hemi-octahedral views per species
const SP_SIZE = CELL * GRID; // 512
const ATLAS = SP_SIZE * 2; // 1024
const OUT_DIR = path.resolve(import.meta.dirname, "../../godot/map/art/forest");
fs.mkdirSync(OUT_DIR, { recursive: true });

function makeRng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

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
  ihdr[8] = 8;
  ihdr[9] = 6;
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = zlib.deflateSync(raw, { level: 6 });
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  fs.writeFileSync(filePath, Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]));
}

// 3D vector helpers.
const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const len = (a) => Math.hypot(a[0], a[1], a[2]);
const norm = (a) => {
  const l = len(a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

// Inverse hemi-octahedral mapping: grid (u, v) in [0, 1]^2 -> upper hemisphere direction (y >= 0).
function hemiOctToDir(u, v) {
  const ox = u * 2 - 1;
  const oz = v * 2 - 1;
  const x = (ox + oz) * 0.5;
  const z = (ox - oz) * 0.5;
  const y = Math.max(0.08, 1.0 - Math.abs(x) - Math.abs(z));
  return norm([x, y, z]);
}

// Build 3D tree geometry: tapered branch segments + serrated 3D foliage clusters (not smooth spheres!).
function buildTree(species) {
  const rng = makeRng(9001 + species * 7919);
  const branches = []; // { a, b, ra, rb, color }
  const leaves = []; // { pos, rad, color, seed, ao }

  const barkOak = [0.22, 0.17, 0.12];
  const barkBeech = [0.30, 0.27, 0.23];
  const barkPine = [0.25, 0.18, 0.13];

  function addBranch(a, b, ra, rb, color) {
    branches.push({ a, b, ra, rb, color });
  }

  // Recursive twig/limb generator for natural broadleaf skeletons.
  function growLimb(start, dir, length, radius, depth, maxDepth, bark, addFoliage, leafPalette) {
    const mid = add(start, mul(dir, length * 0.52));
    mid[0] += (rng() - 0.5) * length * 0.18;
    mid[2] += (rng() - 0.5) * length * 0.18;
    const end = add(start, mul(dir, length));
    end[0] += (rng() - 0.5) * length * 0.22;
    end[2] += (rng() - 0.5) * length * 0.22;
    addBranch(start, mid, radius, radius * 0.78, bark);
    addBranch(mid, end, radius * 0.78, radius * 0.58, bark);

    if (depth >= maxDepth) {
      if (addFoliage) {
        // Cluster of 7..11 fine irregular leaf tufts around each terminal twig (feathery clump!).
        const nTufts = 7 + Math.floor(rng() * 5);
        for (let i = 0; i < nTufts; i++) {
          const theta = rng() * Math.PI * 2;
          const phi = Math.acos(2 * rng() - 1);
          const spread = 0.055 + 0.115 * rng();
          const p = [
            end[0] + Math.sin(phi) * Math.cos(theta) * spread,
            end[1] + Math.cos(phi) * spread * 0.75 + 0.02,
            end[2] + Math.sin(phi) * Math.sin(theta) * spread,
          ];
          const col = leafPalette[Math.floor(rng() * leafPalette.length)];
          const v = 0.85 + 0.30 * rng();
          leaves.push({
            pos: p,
            rad: 0.052 + 0.044 * rng(),
            color: [col[0] * v, col[1] * v, col[2] * v],
            seed: rng() * 100.0,
          });
        }
      }
      return;
    }

    const kids = depth === 0 ? 4 + Math.floor(rng() * 2) : 2 + Math.floor(rng() * 2);
    const baseAz = rng() * Math.PI * 2;
    for (let k = 0; k < kids; k++) {
      const az = baseAz + (k / kids) * Math.PI * 2 + (rng() - 0.5) * 0.65;
      const spread = depth === 0 ? 0.55 + 0.35 * rng() : 0.45 + 0.40 * rng();
      const up = depth === 0 ? 0.55 + 0.35 * rng() : 0.28 + 0.45 * rng();
      const nextDir = norm([
        dir[0] * 0.45 + Math.cos(az) * spread,
        dir[1] * 0.55 + up,
        dir[2] * 0.45 + Math.sin(az) * spread,
      ]);
      const origin = k === 0 ? end : add(mid, mul(sub(end, mid), 0.35 + 0.65 * rng()));
      growLimb(origin, nextDir, length * (0.64 + 0.16 * rng()), radius * 0.62, depth + 1, maxDepth, bark, addFoliage, leafPalette);
    }
  }

  if (species === 0) {
    // Species 0: Tuscan Oak / Sweet Chestnut — broad, lush, irregular multi-lobed crown over a sturdy lower trunk.
    const pal = [
      [0.30, 0.40, 0.17],
      [0.37, 0.46, 0.19],
      [0.25, 0.35, 0.15],
      [0.42, 0.48, 0.22],
    ];
    addBranch([0, -0.44, 0], [0.01, -0.22, -0.01], 0.050, 0.036, barkOak);
    growLimb([0.01, -0.22, -0.01], norm([0.02, 1.0, -0.02]), 0.18, 0.036, 0, 2, barkOak, true, pal);
    // 4 spreading lower-mid limbs so the oak crown is lush, broad, and multi-tiered (never spindly).
    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * Math.PI * 2 + 0.45 + (rng() - 0.5) * 0.35;
      growLimb([0.01, -0.20 + 0.04 * (i % 2), 0.0], norm([Math.cos(a) * 0.92, 0.46, Math.sin(a) * 0.92]), 0.22, 0.026, 1, 2, barkOak, true, pal);
    }
  } else if (species === 1) {
    // Species 1: Apennine Beech — full, tall undulating feathery crown reaching comfortably to y ~ +0.38 (no clipping!).
    const pal = [
      [0.27, 0.41, 0.16],
      [0.34, 0.47, 0.18],
      [0.23, 0.37, 0.15],
      [0.39, 0.49, 0.20],
    ];
    addBranch([0, -0.44, 0], [-0.01, -0.24, 0.01], 0.042, 0.032, barkBeech);
    growLimb([-0.01, -0.24, 0.01], norm([-0.02, 1.0, 0.02]), 0.19, 0.032, 0, 2, barkBeech, true, pal);
    // 5 mid/lower sweeping feathery boughs for a natural full woodland beech crown.
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * Math.PI * 2 + 0.25 + (rng() - 0.5) * 0.3;
      const y0 = -0.20 + (i % 3) * 0.06;
      growLimb([0.0, y0, 0.0], norm([Math.cos(a) * 0.85, 0.52, Math.sin(a) * 0.85]), 0.21, 0.022, 1, 2, barkBeech, true, pal);
    }
  } else if (species === 2) {
    // Species 2: Mediterranean Holm Oak (evergreen) — dense dark rounded-irregular multi-clump crown (NO umbrella!).
    const pal = [
      [0.18, 0.28, 0.14],
      [0.23, 0.33, 0.16],
      [0.15, 0.24, 0.13],
      [0.26, 0.34, 0.17],
    ];
    addBranch([0, -0.44, 0], [0.01, -0.24, 0.0], 0.048, 0.036, barkOak);
    growLimb([0.01, -0.24, 0.0], norm([0.0, 1.0, 0.0]), 0.18, 0.036, 0, 2, barkOak, true, pal);
    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * Math.PI * 2 + 0.3;
      growLimb([0, -0.22, 0], norm([Math.cos(a) * 0.9, 0.38, Math.sin(a) * 0.9]), 0.22, 0.024, 1, 2, barkOak, true, pal);
    }
  } else {
    // Species 3: Alpine/Apennine Norway Spruce / Silver Fir — dark jagged conical whorls.
    const pal = [
      [0.13, 0.24, 0.16],
      [0.16, 0.28, 0.18],
      [0.10, 0.20, 0.14],
      [0.19, 0.30, 0.19],
    ];
    addBranch([0, -0.46, 0], [0, 0.42, 0], 0.046, 0.008, barkPine);
    const tiers = 10;
    for (let t = 0; t < tiers; t++) {
      const frac = t / (tiers - 1); // 0 bottom, 1 top
      const y = -0.32 + frac * 0.72;
      const tierRad = (0.34 * Math.pow(1.0 - frac * 0.86, 0.92)) + 0.03;
      const arms = frac > 0.75 ? 4 : 6 + (t % 3);
      const phase = t * 1.15 + rng() * 0.4;
      for (let k = 0; k < arms; k++) {
        const a = phase + (k / arms) * Math.PI * 2 + (rng() - 0.5) * 0.28;
        const reach = tierRad * (0.78 + 0.34 * rng());
        const droop = -0.055 * (1.0 - frac * 0.75);
        const bEnd = [Math.cos(a) * reach, y + droop, Math.sin(a) * reach];
        addBranch([0, y, 0], bEnd, 0.016 * (1 - frac * 0.6), 0.006, barkPine);
        // Needle bough tufts along each jagged arm.
        const segs = frac > 0.7 ? 2 : 3 + Math.floor(rng() * 2);
        for (let s = 1; s <= segs; s++) {
          const u = s / segs;
          const p = [
            bEnd[0] * u + (rng() - 0.5) * 0.03,
            y + droop * u + (rng() - 0.5) * 0.025,
            bEnd[2] * u + (rng() - 0.5) * 0.03,
          ];
          const col = pal[Math.floor(rng() * pal.length)];
          const v = 0.82 + 0.36 * rng();
          leaves.push({
            pos: p,
            rad: (0.048 + 0.030 * (1 - frac * 0.55)) * (0.8 + 0.4 * rng()),
            color: [col[0] * v, col[1] * v, col[2] * v],
            seed: rng() * 100.0,
          });
        }
      }
    }
    // Pointed spire leader tip.
    for (let s = 0; s < 3; s++) {
      leaves.push({
        pos: [(rng() - 0.5) * 0.015, 0.38 + s * 0.035, (rng() - 0.5) * 0.015],
        rad: 0.036 - s * 0.008,
        color: pal[1],
        seed: rng() * 100.0,
      });
    }
  }

  // Compute crown bounding center & per-cluster interior ambient occlusion!
  let cx = 0, cy = 0, cz = 0;
  for (const lf of leaves) {
    cx += lf.pos[0];
    cy += lf.pos[1];
    cz += lf.pos[2];
  }
  if (leaves.length > 0) {
    cx /= leaves.length;
    cy /= leaves.length;
    cz /= leaves.length;
  }
  const center = [cx, cy, cz];
  let maxDist = 0.01;
  for (const lf of leaves) {
    const d = len(sub(lf.pos, center));
    if (d > maxDist) maxDist = d;
  }
  for (const lf of leaves) {
    const rel = sub(lf.pos, center);
    const radial = len(rel) / maxDist;
    const heightFrac = Math.max(0, Math.min(1, (lf.pos[1] + 0.35) / 0.85));
    // Outer & upper leaves bright, deep inner & lower foliage dark shaded!
    lf.ao = Math.max(0.22, Math.min(1.0, 0.25 + 0.45 * radial + 0.35 * heightFrac));
    lf.outDir = norm([rel[0], rel[1] + 0.18, rel[2]]);
  }

  return { branches, leaves, center, evergreen: species >= 2 };
}

// Render one species from one hemi-octahedral view direction into a CELL x CELL buffer.
function renderCell(tree, viewDir, bareWinter) {
  const colBuf = new Float32Array(CELL * CELL * 4); // RGBA linear
  const nrmBuf = new Float32Array(CELL * CELL * 4); // NX, NY, NZ, AO
  const zBuf = new Float32Array(CELL * CELL);
  zBuf.fill(-1e9);

  // Camera basis looking from +viewDir toward origin.
  const worldUp = Math.abs(viewDir[1]) > 0.96 ? [0, 0, -1] : [0, 1, 0];
  const right = norm(cross(worldUp, viewDir));
  const up = norm(cross(viewDir, right));

  // Project 3D point p -> screen pixel (sx, sy) and depth z (larger = closer to camera).
  const scale = CELL * 0.88; // fits [-0.55, 0.55] comfortably inside cell with margin
  const project = (p) => [
    CELL * 0.5 + dot(p, right) * scale,
    CELL * 0.52 - dot(p, up) * scale,
    dot(p, viewDir),
  ];

  // 1. Rasterize 3D tapered branch capsules (always drawn; extra crisp in winter bare mode!).
  for (const br of tree.branches) {
    const pa = project(br.a);
    const pb = project(br.b);
    const rPixA = Math.max(bareWinter ? 1.15 : 0.85, br.ra * scale);
    const rPixB = Math.max(bareWinter ? 0.85 : 0.65, br.rb * scale);
    const maxR = Math.ceil(Math.max(rPixA, rPixB)) + 1;
    const minX = Math.max(0, Math.floor(Math.min(pa[0], pb[0]) - maxR));
    const maxX = Math.min(CELL - 1, Math.ceil(Math.max(pa[0], pb[0]) + maxR));
    const minY = Math.max(0, Math.floor(Math.min(pa[1], pb[1]) - maxR));
    const maxY = Math.min(CELL - 1, Math.ceil(Math.max(pa[1], pb[1]) + maxR));
    const abx = pb[0] - pa[0];
    const aby = pb[1] - pa[1];
    const ab2 = abx * abx + aby * aby + 1e-6;
    // Perpendicular in screen space for cylindrical normal.
    const abLen = Math.sqrt(ab2);
    const perpX = -aby / abLen;
    const perpY = abx / abLen;

    for (let y = minY; y <= maxY; y++) {
      for (let x = minX; x <= maxX; x++) {
        const px = x + 0.5 - pa[0];
        const py = y + 0.5 - pa[1];
        const t = Math.max(0, Math.min(1, (px * abx + py * aby) / ab2));
        const cx = pa[0] + abx * t;
        const cy = pa[1] + aby * t;
        const dx = x + 0.5 - cx;
        const dy = y + 0.5 - cy;
        const r = rPixA + (rPixB - rPixA) * t;
        const d2 = dx * dx + dy * dy;
        if (d2 > r * r) continue;
        const off = Math.sqrt(Math.max(0, 1 - d2 / (r * r)));
        const z = pa[2] + (pb[2] - pa[2]) * t + (off * r) / scale;
        const idx = y * CELL + x;
        if (z > zBuf[idx]) {
          zBuf[idx] = z;
          const side = (dx * perpX + dy * perpY) / Math.max(r, 0.5);
          const nrm = norm(add(add(mul(right, side * perpX), mul(up, -side * perpY)), mul(viewDir, off)));
          const p4 = idx * 4;
          const barkShade = 0.72 + 0.28 * off;
          colBuf[p4] = br.color[0] * barkShade;
          colBuf[p4 + 1] = br.color[1] * barkShade;
          colBuf[p4 + 2] = br.color[2] * barkShade;
          colBuf[p4 + 3] = 1.0;
          nrmBuf[p4] = nrm[0];
          nrmBuf[p4 + 1] = nrm[1];
          nrmBuf[p4 + 2] = nrm[2];
          nrmBuf[p4 + 3] = 0.42;
        }
      }
    }
  }

  // 2. Rasterize serrated, feathery 3D leaf clusters (skipped for bare winter broadleaf, replaced with fine twig lace!).
  if (bareWinter && !tree.evergreen) {
    // Draw delicate winter bare twig spray around each former leaf cluster so bare trees read as real lacy winter crowns!
    for (const lf of tree.leaves) {
      const c = project(lf.pos);
      const rPix = lf.rad * scale * 0.82;
      const minX = Math.max(0, Math.floor(c[0] - rPix));
      const maxX = Math.min(CELL - 1, Math.ceil(c[0] + rPix));
      const minY = Math.max(0, Math.floor(c[1] - rPix));
      const maxY = Math.min(CELL - 1, Math.ceil(c[1] + rPix));
      for (let y = minY; y <= maxY; y++) {
        for (let x = minX; x <= maxX; x++) {
          const dx = (x + 0.5 - c[0]) / Math.max(rPix, 0.5);
          const dy = (y + 0.5 - c[1]) / Math.max(rPix, 0.5);
          const r2 = dx * dx + dy * dy;
          if (r2 > 1.0) continue;
          const ang = Math.atan2(dy, dx);
          // Fine lacy winter twig pattern (thin radial branches + high-frequency lace).
          const lace = Math.sin(ang * 5.0 + lf.seed) * Math.cos(Math.sqrt(r2) * 7.0 - lf.seed * 1.7);
          if (lace < 0.28 + 0.35 * r2) continue;
          const z = c[2] + (Math.sqrt(1 - r2) * lf.rad) * 0.6;
          const idx = y * CELL + x;
          if (z > zBuf[idx]) {
            zBuf[idx] = z;
            const p4 = idx * 4;
            colBuf[p4] = 0.25 * lf.ao + 0.06;
            colBuf[p4 + 1] = 0.21 * lf.ao + 0.05;
            colBuf[p4 + 2] = 0.17 * lf.ao + 0.04;
            colBuf[p4 + 3] = 0.82;
            nrmBuf[p4] = lf.outDir[0];
            nrmBuf[p4 + 1] = lf.outDir[1];
            nrmBuf[p4 + 2] = lf.outDir[2];
            nrmBuf[p4 + 3] = lf.ao;
          }
        }
      }
    }
  } else {
    for (const lf of tree.leaves) {
      const c = project(lf.pos);
      const rPix = lf.rad * scale;
      const maxR = Math.ceil(rPix * 1.25);
      const minX = Math.max(0, Math.floor(c[0] - maxR));
      const maxX = Math.min(CELL - 1, Math.ceil(c[0] + maxR));
      const minY = Math.max(0, Math.floor(c[1] - maxR));
      const maxY = Math.min(CELL - 1, Math.ceil(c[1] + maxR));

      for (let y = minY; y <= maxY; y++) {
        for (let x = minX; x <= maxX; x++) {
          const dx = (x + 0.5 - c[0]) / Math.max(rPix, 0.5);
          const dy = (y + 0.5 - c[1]) / Math.max(rPix, 0.5);
          const r2 = dx * dx + dy * dy;
          if (r2 > 1.55) continue;
          const r = Math.sqrt(r2);
          const ang = Math.atan2(dy, dx);
          // Irregular serrated leaf-sprig silhouette (eliminates round ball appearance!).
          const serrate =
            0.22 * Math.sin(ang * 4.0 + lf.seed) +
            0.16 * Math.cos(ang * 7.0 - lf.seed * 2.3) +
            0.10 * Math.sin(ang * 11.0 + lf.seed * 0.7);
          const edge = 0.86 + serrate;
          if (r >= edge) continue;
          const t = 1.0 - r / edge;
          const cov = Math.min(1.0, t * 4.5);
          if (cov < 0.25) continue;
          const off = Math.sqrt(Math.max(0, 1.0 - (r / edge) * (r / edge)));
          const z = c[2] + off * lf.rad;
          const idx = y * CELL + x;
          const p4 = idx * 4;
          const prevA = colBuf[p4 + 3];
          // Don't let translucent rim pixels punch alpha holes in already-opaque deeper foliage!
          if (z > zBuf[idx] && (cov >= 0.72 || prevA < 0.5)) {
            zBuf[idx] = z;
            const localN = add(add(mul(right, dx * 0.65), mul(up, -dy * 0.65)), mul(viewDir, off));
            const nrm = norm(add(mul(lf.outDir, 0.68), mul(norm(localN), 0.32)));
            const grain = 0.84 + 0.32 * (0.5 + 0.5 * Math.sin(dx * 13.0 + lf.seed) * Math.cos(dy * 13.0 - lf.seed));
            colBuf[p4] = lf.color[0] * grain;
            colBuf[p4 + 1] = lf.color[1] * grain;
            colBuf[p4 + 2] = lf.color[2] * grain;
            colBuf[p4 + 3] = Math.max(prevA, cov);
            nrmBuf[p4] = nrm[0];
            nrmBuf[p4 + 1] = nrm[1];
            nrmBuf[p4 + 2] = nrm[2];
            nrmBuf[p4 + 3] = lf.ao * (0.72 + 0.28 * off);
          }
        }
      }
    }
  }

  // Dilate RGB colors into empty transparent border pixels (4 passes) so bilinear filtering never bleeds black halos!
  for (let pass = 0; pass < 4; pass++) {
    const prevCol = new Float32Array(colBuf);
    const prevNrm = new Float32Array(nrmBuf);
    for (let y = 0; y < CELL; y++) {
      for (let x = 0; x < CELL; x++) {
        const idx = (y * CELL + x) * 4;
        if (prevCol[idx + 3] > 0.05) continue;
        let sr = 0, sg = 0, sb = 0, nx = 0, ny = 0, nz = 0, ao = 0, w = 0;
        for (let oy = -1; oy <= 1; oy++) {
          const yy = y + oy;
          if (yy < 0 || yy >= CELL) continue;
          for (let ox = -1; ox <= 1; ox++) {
            const xx = x + ox;
            if (xx < 0 || xx >= CELL) continue;
            const ni = (yy * CELL + xx) * 4;
            if (prevCol[ni + 3] > 0.15) {
              sr += prevCol[ni];
              sg += prevCol[ni + 1];
              sb += prevCol[ni + 2];
              nx += prevNrm[ni];
              ny += prevNrm[ni + 1];
              nz += prevNrm[ni + 2];
              ao += prevNrm[ni + 3];
              w++;
            }
          }
        }
        if (w > 0) {
          colBuf[idx] = sr / w;
          colBuf[idx + 1] = sg / w;
          colBuf[idx + 2] = sb / w;
          nrmBuf[idx] = nx / w;
          nrmBuf[idx + 1] = ny / w;
          nrmBuf[idx + 2] = nz / w;
          nrmBuf[idx + 3] = ao / w;
        }
      }
    }
  }

  return { colBuf, nrmBuf };
}

function clamp01(v) {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}
function toByte(v) {
  return Math.round(clamp01(v) * 255);
}

const albedoOut = Buffer.alloc(ATLAS * ATLAS * 4);
const normalOut = Buffer.alloc(ATLAS * ATLAS * 4);
const winterOut = Buffer.alloc(ATLAS * ATLAS * 4);

for (let sp = 0; sp < 4; sp++) {
  const tree = buildTree(sp);
  const spX = (sp % 2) * SP_SIZE;
  const spY = Math.floor(sp / 2) * SP_SIZE;

  for (let gy = 0; gy < GRID; gy++) {
    for (let gx = 0; gx < GRID; gx++) {
      // Cell centers span [0, 1] evenly so corners reach low elevations (~15-20 deg) and center is top-down!
      const u = gx / (GRID - 1);
      const v = gy / (GRID - 1);
      const viewDir = hemiOctToDir(u, v);

      const summer = renderCell(tree, viewDir, false);
      const winter = tree.evergreen ? summer : renderCell(tree, viewDir, true);

      const ox = spX + gx * CELL;
      const oy = spY + gy * CELL;
      for (let y = 0; y < CELL; y++) {
        for (let x = 0; x < CELL; x++) {
          const si = (y * CELL + x) * 4;
          const di = ((oy + y) * ATLAS + (ox + x)) * 4;

          albedoOut[di] = toByte(Math.pow(clamp01(summer.colBuf[si]), 1 / 2.2));
          albedoOut[di + 1] = toByte(Math.pow(clamp01(summer.colBuf[si + 1]), 1 / 2.2));
          albedoOut[di + 2] = toByte(Math.pow(clamp01(summer.colBuf[si + 2]), 1 / 2.2));
          albedoOut[di + 3] = toByte(summer.colBuf[si + 3]);

          const n = norm([summer.nrmBuf[si], summer.nrmBuf[si + 1], summer.nrmBuf[si + 2]]);
          normalOut[di] = toByte(0.5 + 0.5 * n[0]);
          normalOut[di + 1] = toByte(0.5 + 0.5 * n[1]);
          normalOut[di + 2] = toByte(0.5 + 0.5 * n[2]);
          normalOut[di + 3] = toByte(summer.nrmBuf[si + 3]);

          winterOut[di] = toByte(Math.pow(clamp01(winter.colBuf[si]), 1 / 2.2));
          winterOut[di + 1] = toByte(Math.pow(clamp01(winter.colBuf[si + 1]), 1 / 2.2));
          winterOut[di + 2] = toByte(Math.pow(clamp01(winter.colBuf[si + 2]), 1 / 2.2));
          winterOut[di + 3] = toByte(winter.colBuf[si + 3]);
        }
      }
    }
  }
}

writePng(path.join(OUT_DIR, "trees_albedo.png"), ATLAS, ATLAS, albedoOut);
writePng(path.join(OUT_DIR, "trees_normal.png"), ATLAS, ATLAS, normalOut);
writePng(path.join(OUT_DIR, "trees_winter.png"), ATLAS, ATLAS, winterOut);
console.log("Wrote 3 hemi-octahedral tree impostor atlases into", OUT_DIR);
