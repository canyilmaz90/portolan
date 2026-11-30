// Download sources into data/raw/ (gitignored), verify checksums, unzip archives.
// Usage: npm run map:download                (Natural Earth vectors: scripts/map/sources.json)
//        npm run terrain:download            (rasters: scripts/terrain/sources.json)
//        npm run flags:download              (the banners' heraldic figures: data/flags/charges.json)
//        npm run places:download             (the gazetteers and town sizes: data/places/sources.json)

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { RAW_DIR, SOURCES } from "./paths.ts";

interface Source {
  name: string;
  url: string;
  /** The SHA-256 the committed output was built from, checked in preference to `md5`. */
  sha256?: string;
  /** The publisher's MD5 (Harvard Dataverse gives only MD5), checked when there is no `sha256`. */
  md5?: string;
  /** What to save it as, when the URL doesn't end in the file's name. */
  file?: string;
  /** A source its publisher rebuilds in place (GeoNames' daily dumps): the checksum is the copy the committed output
   * was built from, and a newer copy is kept with a warning instead of failing. */
  moving?: boolean;
  /** Archives nested inside the main archive, unpacked further after it: each member is extracted into `into`, and any
   * member that is itself a .zip is then unpacked in place (the Anthromes 12K HYDE.zip -> cropland/grazing.tif.zip
   * -> .tif). */
  nested?: { zip: string; members: string[]; into: string }[];
}

const sha256 = (buf: Uint8Array): string => createHash("sha256").update(buf).digest("hex");
const md5 = (buf: Uint8Array): string => createHash("md5").update(buf).digest("hex");

/** The checksum this source is held to: its sha256, else its publisher's md5. */
const held = (source: Source): { kind: "sha256" | "md5"; sum: string } | undefined =>
  source.sha256 ? { kind: "sha256", sum: source.sha256 } : source.md5 ? { kind: "md5", sum: source.md5 } : undefined;
const matches = (source: Source, buf: Uint8Array): boolean => {
  const h = held(source);
  return !!h && (h.kind === "sha256" ? sha256(buf) : md5(buf)) === h.sum;
};
const digest = (kind: "sha256" | "md5", buf: Uint8Array): string => (kind === "sha256" ? sha256(buf) : md5(buf));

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
  const archive = (source.file ?? source.url).endsWith(".zip");
  const file = join(dir, source.file ?? (archive ? `${source.name}.zip` : basename(source.url)));
  const h = held(source);
  if (!existsSync(file) || (!source.moving && h && !matches(source, readFileSync(file)))) {
    console.log(`downloading ${source.url}`);
    const res = await fetchPolitely(source.url);
    const data = new Uint8Array(await res.arrayBuffer());
    if (h) {
      const actual = digest(h.kind, data);
      if (actual !== h.sum && source.moving) {
        console.warn(`warning: ${source.name} has changed since ${h.sum.slice(0, 12)} (now ${actual.slice(0, 12)}); a build from it may differ`);
      } else if (actual !== h.sum) {
        throw new Error(`${source.name}: checksum mismatch (expected ${h.sum}, got ${actual})`);
      }
    }
    writeFileSync(file, data);
  }
  if (archive) execFileSync("unzip", ["-q", "-o", file, "-d", join(dir, source.name)]);
  for (const n of source.nested ?? []) {
    const into = join(dir, n.into);
    mkdirSync(into, { recursive: true });
    execFileSync("unzip", ["-q", "-o", join(dir, n.zip), ...n.members, "-d", into]);
    for (const m of n.members) {
      if (!m.endsWith(".zip")) continue;
      execFileSync("unzip", ["-q", "-o", join(into, m), "-d", join(into, dirname(m))]);
    }
  }
  console.log(`ok  ${source.name}`);
}
