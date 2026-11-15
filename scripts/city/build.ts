// Makes the surfaces a city is drawn with (godot/map/art/city/, committed) from photographs of the real stuff:
// plaster, masonry, roof tiles, planks, brick, cobbles, earth, grass and brick paving. For each, in the order
// data/city/sources.json lists them (the order the shaders count them in): its color, evened out so that it
// averages to middle gray in linear light (a face's own color tints it, and the photograph gives only the grain,
// the stains and the joints), and its normals (which way each point of it faces, for the sun to catch). Sources come
// from `npm run city:download` into data/raw/city/; their credits go to godot/map/art/city/CREDITS.md.
// Usage: npm run city:build

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import sharp from "sharp";

const root = join(import.meta.dirname, "../..");
const raw = join(root, "data/raw/city");
const out = join(root, "godot/map/art/city");
mkdirSync(out, { recursive: true });

interface Source {
  name: string;
  title: string;
  page: string;
  author: string;
  license: string;
}

/** The side of a surface, in pixels. */
const SIZE = 512;

const toLinear = (v: number): number => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const toSrgb = (v: number): number => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);

const sources = JSON.parse(readFileSync(join(root, "data/city/sources.json"), "utf8")) as Source[];
const credits = ["# Credits", "", "The surfaces a city is drawn with, made by `npm run city:build` from:", ""];
for (const source of sources) {
  const stem = join(raw, source.name, `${source.title}_1K-JPG_`);
  const { data } = await sharp(`${stem}Color.jpg`).resize(SIZE, SIZE, { kernel: "lanczos3" }).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const linear = new Float32Array(data.length);
  const mean = [0, 0, 0];
  for (let i = 0; i < data.length; i++) {
    linear[i] = toLinear(data[i]! / 255);
    mean[i % 3]! += linear[i]! / (data.length / 3);
  }
  const even = Buffer.alloc(data.length);
  for (let i = 0; i < data.length; i++) {
    even[i] = Math.round(255 * toSrgb(Math.min(1, (linear[i]! * 0.5) / mean[i % 3]!)));
  }
  await sharp(even, { raw: { width: SIZE, height: SIZE, channels: 3 } }).jpeg({ quality: 90 }).toFile(join(out, `${source.name}.jpg`));
  await sharp(`${stem}NormalGL.jpg`).resize(SIZE, SIZE, { kernel: "lanczos3" }).removeAlpha().jpeg({ quality: 90 }).toFile(join(out, `${source.name}_n.jpg`));
  credits.push(`- \`${source.name}.jpg\`, \`${source.name}_n.jpg\`: [${source.title}](${source.page}) by ${source.author}, ${source.license}`);
  console.log(`ok  ${source.name}`);
}
writeFileSync(join(out, "CREDITS.md"), credits.join("\n") + "\n");
