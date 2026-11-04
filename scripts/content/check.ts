// Check data/content/ against the map (consistency.ts): provinces and counties as the map draws them, seats, harbors
// and landmarks on their county's land, harbors on the sea, banners and colors. crates/content checks the schema and the
// references first; `npm run content:check` runs both.
// Given province files, it checks only those, so agents writing different provinces at once don't fail on each
// other's unfinished files.
// Usage: npm run content:check
//        npm run content:check -- data/content/provinces/europe/bohemia.json [...]

import { readFileSync } from "node:fs";
import { relative, resolve } from "node:path";
import type { Topology } from "topojson-specification";
import { DETAIL_LEVELS } from "../map/detail.ts";
import type { MapMeta } from "../map/meta.ts";
import { CONTENT_DIR, OUT_META, OUT_TOPO } from "../map/paths.ts";
import { contentProblems } from "./consistency.ts";
import { contentOf, readContentFiles } from "./load.ts";

const only = process.argv.slice(2).map((f) => relative(CONTENT_DIR, resolve(f)).split("\\").join("/"));
const files = readContentFiles();
for (const path of only) if (!(path in files)) console.error(`error: ${path} is not a content file under data/content/`);
if (only.length > 0) for (const path of Object.keys(files)) if (path.startsWith("provinces/") && !only.includes(path)) delete files[path];
const content = contentOf(files);
const meta = JSON.parse(readFileSync(OUT_META, "utf8")) as MapMeta;
const topo = JSON.parse(readFileSync(OUT_TOPO(DETAIL_LEVELS.at(-1)!.name), "utf8")) as Topology;
const { errors, warnings } = contentProblems(content, meta, topo, only.length === 0);
// Resources no county has yet only matter for the whole world.
if (only.length === 0) for (const w of warnings) console.warn(`warning: ${w}`);
for (const e of errors) console.error(`error: ${e}`);
console.log(
  `${errors.length === 0 ? "ok" : "FAILED"} against the map: ${content.provinceIds.length} provinces, ${content.countyIds.length} counties, ` +
    `${content.countyIds.filter((c) => content.counties[c]!.port).length} harbors; ${errors.length} errors${only.length === 0 ? `, ${warnings.length} warnings` : ""}`,
);
process.exit(errors.length === 0 ? 0 : 1);
