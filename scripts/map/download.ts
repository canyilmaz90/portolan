// Download sources into data/raw/ (gitignored), verify checksums, unzip archives.
// Usage: npm run map:download                (Natural Earth vectors: scripts/map/sources.json)
//        npm run terrain:download            (rasters: scripts/terrain/sources.json)

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { RAW_DIR, SOURCES } from "./paths.ts";

interface Source {
  name: string;
  url: string;
  sha256: string;
  /** What to save it as, when the URL doesn't end in the file's name. */
  file?: string;
}

const sha256 = (buf: Uint8Array): string => createHash("sha256").update(buf).digest("hex");

const [sources, dir] = process.argv.length > 3 ? [resolve(process.argv[2]!), resolve(process.argv[3]!)] : [SOURCES, RAW_DIR];
mkdirSync(dir, { recursive: true });
for (const source of JSON.parse(readFileSync(sources, "utf8")) as Source[]) {
  const archive = source.url.endsWith(".zip");
  const file = join(dir, source.file ?? (archive ? `${source.name}.zip` : basename(source.url)));
  if (!existsSync(file) || sha256(readFileSync(file)) !== source.sha256) {
    console.log(`downloading ${source.url}`);
    const res = await fetch(source.url);
    if (!res.ok) throw new Error(`${source.url}: HTTP ${res.status}`);
    const data = new Uint8Array(await res.arrayBuffer());
    const actual = sha256(data);
    if (actual !== source.sha256) {
      throw new Error(`${source.name}: checksum mismatch (expected ${source.sha256}, got ${actual})`);
    }
    writeFileSync(file, data);
  }
  if (archive) execFileSync("unzip", ["-q", "-o", file, "-d", join(dir, source.name)]);
  console.log(`ok  ${source.name}`);
}
