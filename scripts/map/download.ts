// Download sources into data/raw/ (gitignored), verify checksums, unzip archives.
// Usage: npm run map:download                (Natural Earth vectors: scripts/map/sources.json)
//        npm run terrain:download            (rasters: scripts/terrain/sources.json)
//        npm run flags:download              (the banners' heraldic figures: data/flags/charges.json)
//        npm run places:download             (the gazetteers and town sizes: data/places/sources.json)
//        npm run roads:download              (Itiner-e's Roman roads: data/roads/sources.json)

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
  /** A source its publisher rebuilds in place (GeoNames' daily dumps): `sha256` is the copy the committed output was
   * built from, and a newer copy is kept with a warning instead of failing. */
  moving?: boolean;
  /** What the source says it is, for the credits: its version and authors, beside `title`, `page` and `license`. */
  version?: string;
  authors?: string;
}

const sha256 = (buf: Uint8Array): string => createHash("sha256").update(buf).digest("hex");

/** Fetches with a User-Agent that says who asks (Wikimedia wants one), waiting and trying again when told to slow
 * down (HTTP 429) or when a server stumbles. */
async function fetchPolitely(url: string): Promise<Response> {
  for (let attempt = 0; ; attempt++) {
    const res = await fetch(url, { headers: { "User-Agent": "Portolan/0.1 (a grand strategy game; asset download)" } });
    if (res.ok) return res;
    if ((res.status === 429 || res.status >= 500) && attempt < 6) {
      await new Promise((r) => setTimeout(r, 4000 * (attempt + 1)));
      continue;
    }
    throw new Error(`${url}: HTTP ${res.status}`);
  }
}

const [sources, dir] = process.argv.length > 3 ? [resolve(process.argv[2]!), resolve(process.argv[3]!)] : [SOURCES, RAW_DIR];
mkdirSync(dir, { recursive: true });
for (const source of JSON.parse(readFileSync(sources, "utf8")) as Source[]) {
  // Entries with no address are made here (data/flags/charges.json's drawn figures).
  if (!source.url) continue;
  const archive = source.url.endsWith(".zip");
  const file = join(dir, source.file ?? (archive ? `${source.name}.zip` : basename(source.url)));
  if (!existsSync(file) || (!source.moving && sha256(readFileSync(file)) !== source.sha256)) {
    console.log(`downloading ${source.url}`);
    const res = await fetchPolitely(source.url);
    const data = new Uint8Array(await res.arrayBuffer());
    const actual = sha256(data);
    if (actual !== source.sha256 && source.moving) {
      console.warn(`warning: ${source.name} has changed since ${source.sha256.slice(0, 12)} (now ${actual.slice(0, 12)}); a build from it may differ`);
    } else if (actual !== source.sha256) {
      throw new Error(`${source.name}: checksum mismatch (expected ${source.sha256}, got ${actual})`);
    }
    writeFileSync(file, data);
  }
  if (archive) execFileSync("unzip", ["-q", "-o", file, "-d", join(dir, source.name)]);
  console.log(`ok  ${source.name}`);
}
