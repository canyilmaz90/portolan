// Land far from the rest of its region. Natural Earth puts many remote islands in a mainland's admin-1 unit or
// country, so a region could own an island thousands of km away (Kerguelen in Madagascar). Every group of a
// region's land more than REMOTE_KM from its main land, hopping from island to island, needs a decision in
// data/map/remote-islands.json: it becomes its own region, unplayable land (drawn with its name, never owned),
// joins another region, or stays where it is. A remote group without a decision fails the build.

import type { Continent } from "./lib.ts";
import { haversineKm, slug } from "./lib.ts";
import { containsPoint } from "./geom.ts";
import { groupNearby, type LandPart } from "./islands.ts";
import { interiorPoint } from "./places.ts";
import { sampleKm } from "./sphere.ts";

/** Land further than this (km) from the rest of its region is remote. */
export const REMOTE_KM = 300;
/** A decision's point must be within this (km) of the group's land. */
const MATCH_KM = 150;

export interface RemoteDecision {
  name: string;
  /** A point on or near the group, [lon, lat]. */
  at: [number, number];
  /** "own": a region of its own; "unplayable": drawn and named, never owned; "keep": stays; else the id of the region it joins. */
  to: string;
  /** For a new region; the default is the continent of the region the land comes from. */
  continent?: Continent;
  note?: string;
}

export interface NewRegion {
  id: string;
  name: string;
  continent: Continent;
  playable: boolean;
}

export interface RemoteResult {
  parts: LandPart[];
  regions: NewRegion[];
  /** Real land moved between regions, for their areas. */
  moved: { from: string; to: string; km2: number }[];
  /** Remote groups without a decision, and decisions that match nothing. */
  problems: string[];
}

/**
 * Apply the decisions to the parts. `regionIds` are the regions that exist already (a decision may send land
 * to one); land of a region for which `skip` is true (unplayable, like Antarctica) is left alone. `namesAt`
 * suggests names for a point, for the message about a group without a decision.
 */
export function detachRemote(
  parts: LandPart[],
  decisions: RemoteDecision[],
  continentOf: (region: string) => Continent,
  regionIds: Set<string>,
  skip: (region: string) => boolean,
  namesAt: (lonLat: [number, number]) => string[] = () => [],
): RemoteResult {
  const group = groupNearby(parts, REMOTE_KM);
  const groups = new Map<number, number[]>();
  group.forEach((g, i) => groups.set(g, [...(groups.get(g) ?? []), i]));
  // A region's main land is the group holding its biggest island (or mainland); outlines of small islands only
  // count when the region has nothing else.
  const mainOf = new Map<string, number>();
  const rank = (i: number) => (parts[i]!.outline ? 0 : 1e9) + parts[i]!.landKm2;
  parts.forEach((p, i) => {
    const best = mainOf.get(p.region);
    if (best === undefined || rank(i) > rank(best)) mainOf.set(p.region, i);
  });
  const remote = [...groups.values()].filter((members) => {
    const region = parts[members[0]!]!.region;
    return !skip(region) && group[mainOf.get(region)!] !== group[members[0]!];
  });

  const samples = parts.map((p) => sampleKm(p.rings[0]!, 10));
  const distance = (at: [number, number], members: number[]) =>
    members.some((i) => containsPoint({ type: "Polygon", coordinates: parts[i]!.rings }, at))
      ? 0
      : Math.min(...members.flatMap((i) => samples[i]!.map((p) => haversineKm(at, p))));
  const problems: string[] = [];
  const used = new Set<RemoteDecision>();
  const regions = new Map<string, NewRegion>();
  const moved: RemoteResult["moved"] = [];
  const out = parts.map((p) => ({ ...p }));
  for (const members of remote) {
    const from = parts[members[0]!]!.region;
    const km2 = Math.round(members.reduce((sum, i) => sum + parts[i]!.landKm2, 0));
    const matches = decisions.filter((d) => distance(d.at, members) <= MATCH_KM);
    if (matches.length !== 1) {
      const biggest = members.reduce((a, i) => (parts[i]!.landKm2 > parts[a]!.landKm2 ? i : a));
      const at = interiorPoint(parts[biggest]!.rings).map((v) => Math.round(v * 100) / 100) as [number, number];
      const names = namesAt(at);
      problems.push(
        `${from}: remote land at [${at.join(", ")}]${names.length > 0 ? ` (${names.join(" / ")})` : ""}, ${km2} km² of land, has ` +
          (matches.length === 0 ? "no decision" : `${matches.length} decisions (${matches.map((d) => d.name).join(", ")})`),
      );
      continue;
    }
    const decision = matches[0]!;
    used.add(decision);
    if (decision.to === "keep") continue;
    let to = decision.to;
    if (to === "own" || to === "unplayable") {
      to = slug(decision.name);
      const existing = regions.get(to);
      if (existing && existing.playable !== (decision.to === "own")) problems.push(`${decision.name}: decisions disagree on whether it's playable`);
      if (!existing && regionIds.has(to)) problems.push(`${decision.name}: region id ${to} is taken`);
      regions.set(to, { id: to, name: decision.name, continent: decision.continent ?? continentOf(from), playable: decision.to === "own" });
    } else if (!regionIds.has(to)) {
      problems.push(`${decision.name}: no region ${to} to join`);
      continue;
    }
    for (const i of members) out[i]!.region = to;
    moved.push({ from, to, km2 });
  }
  for (const d of decisions) if (!used.has(d)) problems.push(`decision "${d.name}" at [${d.at.join(", ")}] matches no remote land`);
  return { parts: out, regions: [...regions.values()], moved, problems };
}
