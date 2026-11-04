import { readFileSync } from "node:fs";
import type { Topology } from "topojson-specification";
import { describe, expect, it } from "vitest";
import { DETAIL_LEVELS } from "../map/detail.ts";
import type { MapMeta } from "../map/meta.ts";
import { OUT_META, OUT_TOPO } from "../map/paths.ts";
import { contentProblems } from "./consistency.ts";
import { loadContent } from "./load.ts";

describe("game content", () => {
  it("fits the map: playable regions, the map's subregions, seats, harbors and landmarks on their land", () => {
    const meta = JSON.parse(readFileSync(OUT_META, "utf8")) as MapMeta;
    const topo = JSON.parse(readFileSync(OUT_TOPO(DETAIL_LEVELS.at(-1)!.name), "utf8")) as Topology;
    expect(contentProblems(loadContent(), meta, topo).errors).toEqual([]);
    // Every one of some 6,000 seats and harbors and 1,500 landmarks tested against its subregion's polygons takes a while.
  }, 60_000);
});
