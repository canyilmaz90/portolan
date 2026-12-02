#!/usr/bin/env node
// Draws the hemi-octahedral tree impostor atlases for Portolan's trees (P-18): every tree on the map, in the woods
// and standing alone, is one of these pictures turned to face the camera (forest.gd, forest_impostor.gdshader).
//   godot/map/art/forest/trees_albedo.png  (12 species x 4x4 hemi-octahedral views, sRGB RGBA)
//   godot/map/art/forest/trees_normal.png  (linear RGBA: RGB = object-space normal, A = crown AO; bark flagged by A < 0.1)
//   godot/map/art/forest/trees_winter.png  (the same views bare for the deciduous species, as the summer's for evergreens)
//
// Layout: 4 x 3 species (each 512 x 512), each cut into 4 x 4 views of 128 x 128, looking from the hemisphere's
// directions (top-down in the middle, low around the rim).
//   0 Oak / sweet chestnut (deciduous: broad, many-lobed)     1 Beech (deciduous: tall, full)
//   2 Holm oak (evergreen: dense, dark, rounded)              3 Spruce / silver fir (evergreen: dark tiered spire)
//   4 Italian cypress (evergreen: a dark narrow flame)        5 Black poplar (deciduous: tall, open, oval)
//   6 Olive (evergreen: low, gnarled, silver grey-green)      7 Pollard willow / maple (deciduous: a mop on a stump)
//   8 Scots / maritime pine (evergreen: bare bole, flat top)  9 Birch (deciduous: white stem, light airy crown)
//   10 Walnut / field oak standing alone (deciduous: a broad dome on a short trunk)
//   11 Shrub: hawthorn, blackthorn, hazel (deciduous: a low mound, no trunk)
//   12 Larch (deciduous conifer: a light open cone, gold in autumn, bare in winter)
//   13 Tropical broadleaf (evergreen: a broad irregular cauliflower crown of many greens)
//   14 Tropical emergent (evergreen: a tall bare bole, a wide flat crown in a few masses, over the canopy)
//   15 Acacia (evergreen here: a flat, wide, thin crown on a forked trunk: the savanna's)
//   16 Baobab (a thick swollen trunk and a short sparse crown of stubby limbs)
//   17 Palm (coconut or date: a clean stem and a star of long drooping fronds)
//   18 Bamboo (a dense clump of tall arching culms, light green)
//   19 Aleppo / black pine (evergreen: an irregular open crown in tiers, flattening with age)
// Run: node scripts/forest/build_impostors.mjs

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const CELL = 128;
const GRID = 4; // 4x4 hemi-octahedral views per species
const SP_SIZE = CELL * GRID; // 512
const COLS = 4;
const ROWS = 5;
const SPECIES = COLS * ROWS;
const ATLAS_W = SP_SIZE * COLS; // 2048
const ATLAS_H = SP_SIZE * ROWS; // 2560
const EVERGREEN = new Set([2, 3, 4, 6, 8, 13, 14, 15, 16, 17, 18, 19]);
// The normal atlas's alpha on bark (trunks and limbs), so the shader can tell them from foliage.
const BARK = 0.05;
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
  } else if (species === 3) {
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
  } else if (species === 4) {
    // Species 4: Italian cypress (Cupressus sempervirens) — a dark narrow flame from near the ground to a point, its
    // foliage in dense upward-swept sprays (the cypresses of Tuscan villas and boundaries in Gozzoli and Leonardo).
    const pal = [
      [0.11, 0.19, 0.11],
      [0.14, 0.22, 0.12],
      [0.09, 0.16, 0.10],
      [0.16, 0.24, 0.13],
    ];
    addBranch([0, -0.46, 0], [0, 0.38, 0], 0.030, 0.006, barkPine);
    const n = 150;
    for (let i = 0; i < n; i++) {
      const t = rng(); // 0 bottom .. 1 top
      const y = -0.40 + t * 0.86;
      // Widest about a third of the way up, tapering to a sharp tip.
      const prof = Math.pow(Math.sin(Math.PI * Math.min(1, 0.18 + t * 0.86)), 0.8) * (1 - 0.55 * t);
      const r = 0.085 * prof * (0.6 + 0.5 * rng());
      const a = rng() * Math.PI * 2;
      const col = pal[Math.floor(rng() * pal.length)];
      const v = 0.82 + 0.34 * rng();
      leaves.push({
        pos: [Math.cos(a) * r, y, Math.sin(a) * r],
        rad: (0.030 + 0.022 * prof) * (0.8 + 0.4 * rng()),
        color: [col[0] * v, col[1] * v, col[2] * v],
        seed: rng() * 100.0,
      });
    }
  } else if (species === 5) {
    // Species 5: Black poplar (Populus nigra) — tall and open, an uneven oval crown of upswept limbs over a pale stem
    // (the rows along the Po plain's ditches and rivers; the Lombardy form came only in the 18th century).
    const pal = [
      [0.30, 0.42, 0.18],
      [0.36, 0.47, 0.21],
      [0.27, 0.38, 0.17],
      [0.40, 0.50, 0.25],
    ];
    const bark = [0.36, 0.33, 0.28];
    addBranch([0, -0.46, 0], [0.01, 0.36, 0], 0.034, 0.010, bark);
    // Limbs all the way up the stem, short and upswept, so the crown is a tall uneven oval reaching low.
    for (let i = 0; i < 11; i++) {
      const t = i / 10;
      const y = -0.30 + t * 0.62;
      const a = i * 2.3 + (rng() - 0.5) * 0.6;
      const lean = 0.55 - 0.25 * t;
      const reach = (0.09 + 0.10 * Math.sin(Math.PI * (0.15 + 0.8 * t))) * (0.75 + 0.5 * rng());
      growLimb([0.01, y, 0], norm([Math.cos(a) * lean, 1.0, Math.sin(a) * lean]), reach, 0.012, 2, 2, bark, true, pal);
    }
  } else if (species === 6) {
    // Species 6: Olive — low and gnarled, two or three leaning stems from one stool, a loose wide crown of small
    // silver grey-green leaves (the old trees of the Tuscan and southern hills, never clipped into a dome).
    const pal = [
      [0.36, 0.40, 0.30],
      [0.42, 0.45, 0.34],
      [0.31, 0.36, 0.26],
      [0.47, 0.49, 0.38],
    ];
    const bark = [0.33, 0.30, 0.26];
    for (let k = 0; k < 3; k++) {
      const a = k * 2.2 + rng() * 0.6;
      const top = [Math.cos(a) * 0.10, -0.18 + rng() * 0.05, Math.sin(a) * 0.10];
      const mid = [Math.cos(a + 0.8) * 0.05, -0.32, Math.sin(a + 0.8) * 0.05];
      addBranch([0, -0.46, 0], mid, 0.040, 0.032, bark);
      addBranch(mid, top, 0.032, 0.024, bark);
      growLimb(top, norm([Math.cos(a) * 0.9, 0.55, Math.sin(a) * 0.9]), 0.17, 0.02, 1, 2, bark, true, pal);
      growLimb(top, norm([Math.cos(a + 1.2) * 0.6, 0.8, Math.sin(a + 1.2) * 0.6]), 0.15, 0.018, 1, 2, bark, true, pal);
    }
  } else if (species === 7) {
    // Species 7: A pollard (white willow by the water, field maple or elm in the piantata) — a thick short stump cut
    // back every few years, crowned by a round mop of straight young shoots.
    const pal = [
      [0.34, 0.43, 0.24],
      [0.39, 0.47, 0.28],
      [0.30, 0.39, 0.21],
      [0.43, 0.50, 0.31],
    ];
    const bark = [0.28, 0.25, 0.20];
    addBranch([0, -0.46, 0], [0.01, -0.24, 0.0], 0.064, 0.058, bark);
    // Its head of shoots spreads wide and low from the cut, a mop wider than it is tall.
    for (let i = 0; i < 26; i++) {
      const a = rng() * Math.PI * 2;
      const lean = 0.55 + 0.9 * rng();
      const dir = norm([Math.cos(a) * lean, 1.0, Math.sin(a) * lean]);
      growLimb([0.01, -0.24, 0], dir, 0.2 + 0.1 * rng(), 0.012, 2, 2, bark, true, pal);
    }
  } else if (species === 8) {
    // Species 8: Scots pine (the north and east) / maritime pine (the Mediterranean shores) — a tall bare bole, its
    // flat-topped irregular crown in a few dark clumps.
    const pal = [
      [0.14, 0.24, 0.15],
      [0.18, 0.28, 0.17],
      [0.12, 0.21, 0.14],
      [0.21, 0.30, 0.18],
    ];
    const bark = [0.46, 0.30, 0.20];
    addBranch([0, -0.46, 0], [0.02, 0.30, 0.01], 0.032, 0.012, bark);
    // Its crown in uneven whorls from a third of the way up, widest below the top, the top rounded off.
    for (let i = 0; i < 9; i++) {
      const t = i / 8;
      const y = -0.12 + t * 0.48;
      const a = i * 2.4 + rng() * 0.8;
      const reach = (0.10 + 0.15 * Math.sin(Math.PI * Math.min(1, 0.25 + t * 0.8))) * (0.7 + 0.5 * rng());
      const end = [Math.cos(a) * reach, y + 0.04 * rng(), Math.sin(a) * reach];
      addBranch([0.02, y - 0.03, 0.01], end, 0.012, 0.006, bark);
      for (let k = 0; k < 7; k++) {
        const col = pal[Math.floor(rng() * pal.length)];
        const v = 0.82 + 0.34 * rng();
        leaves.push({
          pos: [end[0] * (0.5 + 0.6 * rng()) + (rng() - 0.5) * 0.08, end[1] + (rng() - 0.3) * 0.07, end[2] * (0.5 + 0.6 * rng()) + (rng() - 0.5) * 0.08],
          rad: 0.042 + 0.028 * rng(),
          color: [col[0] * v, col[1] * v, col[2] * v],
          seed: rng() * 100.0,
        });
      }
    }
  } else if (species === 9) {
    // Species 9: Birch — a slender white stem and a light, airy, narrow crown of small pale leaves.
    const pal = [
      [0.40, 0.50, 0.22],
      [0.46, 0.55, 0.26],
      [0.36, 0.46, 0.20],
      [0.50, 0.57, 0.30],
    ];
    const bark = [0.80, 0.78, 0.72];
    addBranch([0, -0.46, 0], [0.01, 0.30, 0.0], 0.026, 0.008, bark);
    for (let i = 0; i < 7; i++) {
      const a = rng() * Math.PI * 2;
      const y = -0.16 + i * 0.065;
      growLimb([0.01, y, 0], norm([Math.cos(a) * 0.7, 0.75, Math.sin(a) * 0.7]), 0.13 - i * 0.008, 0.010, 1, 2, bark, true, pal);
    }
    for (const lf of leaves) lf.rad *= 0.72;
  } else if (species === 10) {
    // Species 10: A walnut or an oak left standing in a field — a short trunk under a broad, low, round dome.
    const pal = [
      [0.28, 0.39, 0.15],
      [0.34, 0.44, 0.18],
      [0.24, 0.34, 0.14],
      [0.38, 0.46, 0.20],
    ];
    addBranch([0, -0.46, 0], [0.0, -0.26, 0.0], 0.052, 0.044, barkOak);
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2 + (rng() - 0.5) * 0.4;
      growLimb([0.0, -0.27, 0.0], norm([Math.cos(a), 0.42, Math.sin(a)]), 0.22, 0.03, 1, 2, barkOak, true, pal);
    }
    growLimb([0.0, -0.27, 0.0], [0, 1, 0], 0.18, 0.03, 1, 2, barkOak, true, pal);
  } else if (species === 12) {
    // Species 12: Larch — a narrow open cone of short horizontal branches, light green tufts.
    const pal = [
      [0.36, 0.48, 0.20],
      [0.42, 0.53, 0.24],
      [0.32, 0.44, 0.18],
      [0.46, 0.56, 0.27],
    ];
    addBranch([0, -0.46, 0], [0, 0.40, 0], 0.036, 0.006, barkPine);
    for (let t = 0; t < 12; t++) {
      const frac = t / 11;
      const y = -0.30 + frac * 0.68;
      const reach = 0.24 * (1 - frac * 0.85) + 0.02;
      for (let k = 0; k < 4; k++) {
        const a = t * 1.7 + (k / 4) * Math.PI * 2 + (rng() - 0.5) * 0.5;
        const end = [Math.cos(a) * reach, y - 0.02, Math.sin(a) * reach];
        addBranch([0, y, 0], end, 0.010, 0.004, barkPine);
        for (let u = 1; u <= 3; u++) {
          const col = pal[Math.floor(rng() * pal.length)];
          const v = 0.85 + 0.3 * rng();
          leaves.push({ pos: [end[0] * u / 3, y - 0.02 * u / 3 + (rng() - 0.5) * 0.02, end[2] * u / 3], rad: 0.026 + 0.018 * rng(), color: [col[0] * v, col[1] * v, col[2] * v], seed: rng() * 100.0 });
        }
      }
    }
  } else if (species === 13) {
    // Species 13: Tropical broadleaf — a broad irregular crown of rounded masses, each its own green.
    const pals = [
      [[0.20, 0.38, 0.14], [0.25, 0.43, 0.16]],
      [[0.30, 0.46, 0.17], [0.35, 0.50, 0.20]],
      [[0.16, 0.32, 0.13], [0.21, 0.36, 0.15]],
    ];
    addBranch([0, -0.46, 0], [0.01, -0.18, 0], 0.045, 0.036, barkOak);
    for (let i = 0; i < 7; i++) {
      const a = (i / 7) * Math.PI * 2 + rng() * 0.6;
      const pal = pals[Math.floor(rng() * pals.length)];
      growLimb([0.01, -0.18, 0], norm([Math.cos(a) * 0.9, 0.5 + 0.3 * rng(), Math.sin(a) * 0.9]), 0.2 + 0.06 * rng(), 0.024, 1, 2, barkOak, true, pal);
    }
  } else if (species === 14) {
    // Species 14: A tropical emergent — a tall pale bole and a wide flat crown in a few masses.
    const pal = [
      [0.26, 0.42, 0.16],
      [0.32, 0.47, 0.19],
      [0.22, 0.38, 0.14],
    ];
    const bark = [0.55, 0.50, 0.42];
    addBranch([0, -0.46, 0], [0.01, 0.08, 0], 0.034, 0.026, bark);
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * Math.PI * 2 + rng() * 0.5;
      growLimb([0.01, 0.08, 0], norm([Math.cos(a), 0.3, Math.sin(a)]), 0.22, 0.018, 1, 2, bark, true, pal);
    }
    for (const lf of leaves) lf.pos[1] = Math.min(lf.pos[1], 0.3 + 0.06 * rng());
  } else if (species === 15) {
    // Species 15: Acacia (umbrella thorn) — a forked trunk under a wide, flat, thin crown.
    const pal = [
      [0.34, 0.42, 0.18],
      [0.40, 0.46, 0.21],
      [0.30, 0.38, 0.16],
    ];
    const bark = [0.34, 0.29, 0.24];
    for (let k = 0; k < 3; k++) {
      const a = k * 2.1 + rng() * 0.5;
      const top = [Math.cos(a) * 0.14, 0.02 + 0.04 * rng(), Math.sin(a) * 0.14];
      addBranch([0, -0.46, 0], [0, -0.2, 0], 0.026, 0.022, bark);
      addBranch([0, -0.2, 0], top, 0.02, 0.012, bark);
    }
    for (let i = 0; i < 150; i++) {
      const a = rng() * Math.PI * 2;
      const r = 0.36 * Math.sqrt(rng());
      const col = pal[Math.floor(rng() * pal.length)];
      const v = 0.85 + 0.3 * rng();
      leaves.push({ pos: [Math.cos(a) * r, 0.05 + 0.05 * rng() - 0.08 * r, Math.sin(a) * r], rad: 0.04 + 0.02 * rng(), color: [col[0] * v, col[1] * v, col[2] * v], seed: rng() * 100.0 });
    }
  } else if (species === 16) {
    // Species 16: Baobab — a thick swollen trunk and a short sparse crown of stubby limbs.
    const pal = [
      [0.32, 0.42, 0.18],
      [0.38, 0.46, 0.21],
    ];
    const bark = [0.52, 0.45, 0.38];
    addBranch([0, -0.46, 0], [0, -0.05, 0], 0.11, 0.08, bark);
    for (let i = 0; i < 7; i++) {
      const a = (i / 7) * Math.PI * 2 + rng() * 0.6;
      growLimb([0, -0.05, 0], norm([Math.cos(a), 0.6, Math.sin(a)]), 0.14, 0.03, 1, 2, bark, true, pal);
    }
    for (const lf of leaves) lf.rad *= 0.8;
  } else if (species === 17) {
    // Species 17: A palm — a clean slightly leaning stem and a star of long drooping fronds.
    const pal = [
      [0.30, 0.44, 0.17],
      [0.36, 0.48, 0.20],
      [0.26, 0.40, 0.15],
    ];
    const bark = [0.45, 0.40, 0.33];
    const top = [0.05, 0.22, 0.02];
    addBranch([0, -0.46, 0], top, 0.022, 0.018, bark);
    for (let k = 0; k < 14; k++) {
      const a = (k / 14) * Math.PI * 2 + rng() * 0.3;
      const reach = 0.26 + 0.06 * rng();
      for (let u = 1; u <= 9; u++) {
        const t = u / 9;
        const col = pal[Math.floor(rng() * pal.length)];
        leaves.push({ pos: [top[0] + Math.cos(a) * reach * t, top[1] + 0.06 * t - 0.2 * t * t, top[2] + Math.sin(a) * reach * t], rad: 0.04 * (1.1 - 0.5 * t), color: col, seed: rng() * 100.0 });
      }
    }
  } else if (species === 18) {
    // Species 18: Bamboo — a dense clump of tall arching culms in light feathery green.
    const pal = [
      [0.42, 0.54, 0.22],
      [0.48, 0.58, 0.26],
      [0.38, 0.50, 0.20],
    ];
    const bark = [0.50, 0.55, 0.30];
    for (let k = 0; k < 16; k++) {
      const a = rng() * Math.PI * 2;
      const r = 0.06 * rng();
      const lean = 0.15 + 0.35 * rng();
      const base = [Math.cos(a) * r, -0.46, Math.sin(a) * r];
      const end = [base[0] + Math.cos(a) * lean * 0.5, 0.28 + 0.1 * rng(), base[2] + Math.sin(a) * lean * 0.5];
      addBranch(base, end, 0.008, 0.005, bark);
      for (let u = 4; u <= 10; u++) {
        const t = u / 10;
        const col = pal[Math.floor(rng() * pal.length)];
        leaves.push({ pos: [base[0] + (end[0] - base[0]) * t + (rng() - 0.5) * 0.05, base[1] + (end[1] - base[1]) * t, base[2] + (end[2] - base[2]) * t + (rng() - 0.5) * 0.05], rad: 0.03 + 0.012 * rng(), color: col, seed: rng() * 100.0 });
      }
    }
  } else if (species === 19) {
    // Species 19: Aleppo / black pine — an open irregular crown in a few tiers of clumps, flattening at the top.
    const pal = [
      [0.20, 0.32, 0.16],
      [0.25, 0.36, 0.18],
      [0.17, 0.28, 0.14],
    ];
    const bark = [0.42, 0.30, 0.22];
    addBranch([0, -0.46, 0], [0.04, 0.16, 0.0], 0.03, 0.016, bark);
    for (let i = 0; i < 8; i++) {
      const a = i * 2.3 + rng() * 0.7;
      const y = -0.16 + 0.05 * i + 0.04 * rng();
      const reach = 0.12 + 0.13 * rng() * (1 - i / 10);
      const end = [Math.cos(a) * reach, y + 0.08, Math.sin(a) * reach];
      addBranch([0.02, y, 0], end, 0.012, 0.006, bark);
      for (let k = 0; k < 6; k++) {
        const col = pal[Math.floor(rng() * pal.length)];
        const v = 0.85 + 0.3 * rng();
        leaves.push({ pos: [end[0] + (rng() - 0.5) * 0.1, end[1] + (rng() - 0.4) * 0.05, end[2] + (rng() - 0.5) * 0.1], rad: 0.04 + 0.025 * rng(), color: [col[0] * v, col[1] * v, col[2] * v], seed: rng() * 100.0 });
      }
    }
  } else {
    // Species 11: A shrub (hawthorn, blackthorn, hazel, bramble) — a low irregular mound of dark leaves, no trunk.
    const pal = [
      [0.24, 0.32, 0.14],
      [0.29, 0.37, 0.16],
      [0.20, 0.28, 0.12],
      [0.33, 0.40, 0.19],
    ];
    const bark = [0.24, 0.20, 0.16];
    for (let i = 0; i < 9; i++) {
      const a = rng() * Math.PI * 2;
      const r = 0.05 + 0.12 * rng();
      growLimb([Math.cos(a) * r * 0.3, -0.46, Math.sin(a) * r * 0.3], norm([Math.cos(a) * 0.8, 0.9, Math.sin(a) * 0.8]), 0.14 + 0.05 * rng(), 0.012, 1, 2, bark, true, pal);
    }
    for (const lf of leaves) {
      lf.pos[1] = Math.min(lf.pos[1], -0.02 - 0.08 * rng());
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

  return { branches, leaves, center, evergreen: EVERGREEN.has(species) };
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
    const rPixA = Math.max(bareWinter ? 1.35 : 0.85, br.ra * scale * (bareWinter ? 1.06 : 1.0));
    const rPixB = Math.max(bareWinter ? 1.05 : 0.65, br.rb * scale * (bareWinter ? 1.06 : 1.0));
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
          nrmBuf[p4 + 3] = BARK;
        }
      }
    }
  }

  // 2. Rasterize serrated, feathery 3D leaf clusters (skipped for bare winter broadleaf, replaced with fine twig lace!).
  if (bareWinter && !tree.evergreen) {
    // Draw a full, interwoven winter bare twig crown spanning the summer leaf reach so bare deciduous woods read
    // as real dense branching twig canopies (still lacy and see-through, especially toward the rim) that survive
    // mipmapping instead of shrinking into dots.
    for (const lf of tree.leaves) {
      const c = project(lf.pos);
      const rPix = lf.rad * scale * 0.98;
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
          const r = Math.sqrt(r2);
          const ang = Math.atan2(dy, dx);
          // Crisper, slightly airier branching twig lace: clear dark limbs and fine pinholes show through up close
          // (unmistakably bare winter twigs, never solid foliage) while keeping full crown span at mid distance.
          const laceA = Math.sin(ang * 4.0 + lf.seed + r * 2.0) * Math.cos(r * 5.2 - lf.seed * 1.7);
          const laceB = Math.cos(ang * 7.0 - lf.seed * 2.1 - r * 1.5) * Math.sin(r * 7.8 + lf.seed * 0.8);
          const lace = Math.max(laceA, 0.72 * laceB);
          if (lace < 0.14 + 0.44 * r2) continue;
          const z = c[2] + (Math.sqrt(1 - r2) * lf.rad) * 0.6;
          const idx = y * CELL + x;
          if (z > zBuf[idx]) {
            zBuf[idx] = z;
            const p4 = idx * 4;
            const twigVar = 0.84 + 0.30 * (0.5 + 0.5 * lace);
            colBuf[p4] = (0.24 * lf.ao + 0.06) * twigVar;
            colBuf[p4 + 1] = (0.20 * lf.ao + 0.05) * twigVar;
            colBuf[p4 + 2] = (0.16 * lf.ao + 0.04) * twigVar;
            colBuf[p4 + 3] = Math.min(1.0, 0.82 + 0.16 * (1.0 - r2));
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

const albedoOut = Buffer.alloc(ATLAS_W * ATLAS_H * 4);
const normalOut = Buffer.alloc(ATLAS_W * ATLAS_H * 4);
const winterOut = Buffer.alloc(ATLAS_W * ATLAS_H * 4);

for (let sp = 0; sp < SPECIES; sp++) {
  const tree = buildTree(sp);
  const spX = (sp % COLS) * SP_SIZE;
  const spY = Math.floor(sp / COLS) * SP_SIZE;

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
          const di = ((oy + y) * ATLAS_W + (ox + x)) * 4;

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

writePng(path.join(OUT_DIR, "trees_albedo.png"), ATLAS_W, ATLAS_H, albedoOut);
writePng(path.join(OUT_DIR, "trees_normal.png"), ATLAS_W, ATLAS_H, normalOut);
writePng(path.join(OUT_DIR, "trees_winter.png"), ATLAS_W, ATLAS_H, winterOut);
console.log("Wrote 3 hemi-octahedral tree impostor atlases into", OUT_DIR);
