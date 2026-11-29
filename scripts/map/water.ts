// Lakes and rivers as they were around 1000 AD, drawn over the land. Natural Earth's admin-1 land takes in lake
// water (Michigan's 250,057 km² include its share of the Great Lakes), so lakes are drawn on top of the regions
// rather than cut out of them, and region areas subtract them (build.ts). Dam reservoirs are left out, apart from
// natural lakes a dam has only raised (data/map/lakes.json), and their rivers run where the reservoir is now;
// lakes that have shrunk since (the Aral Sea, Lake Chad) take their historic extent; lakes missing from those sources
// are hand-kept in data/map/lakes.json with their historical evidence.

import type { Feature, FeatureCollection, LineString, MultiLineString, MultiPolygon, Polygon, Position } from "geojson";
import mapshaper from "mapshaper";
import { containsPoint, polygonsOf } from "./geom.ts";
import { slug } from "./lib.ts";
import { LAKES, LAKES_EUROPE, LAKES_HISTORIC, LAKES_NORTH_AMERICA, RIVERS, RIVERS_EUROPE, RIVERS_NORTH_AMERICA } from "./paths.ts";
import { interiorPoint } from "./places.ts";
import { areaKm2 } from "./sphere.ts";

type Shape = Polygon | MultiPolygon;
type Line = LineString | MultiLineString;

/** Lakes smaller than this (km², once cut to the land) are left out. */
export const MIN_LAKE_KM2 = 50;
/** The extra Europe and North America rivers go down to scale rank 12; past this they'd be brooks next to the rest of the world. */
const MAX_SUPPLEMENT_RANK = 10;
/** A supplementary river mostly within this (degrees) of a main one is the same river. */
const SAME_RIVER_DEG = 0.03;

export interface LakeRules {
  /** Reservoirs that were lakes before their dam (Lake Zaysan): kept. */
  naturalReservoirs: string[];
  /**
   * Dam reservoirs the sources file as lakes, mostly unnamed (the Dnieper's at Kaniv, the Euphrates' at Birecik):
   * the lake holding `at` (lon, lat) is left out, and its river runs on where it ran before the dam.
   */
  reservoirs: { name: string; at: [number, number] }[];
  /** Display names by source name, or by `ne_id:<id>` where only one source feature is mislabeled. */
  rename: Record<string, string>;
  /** Display names of lakes whose Natural Earth outline is too coarse (a few ruled sides): drawn rounded at the finest detail. */
  smooth?: string[];
  /** Source names of lakes to leave out: parts of a bigger lake that Natural Earth also has on their own. */
  ignore: string[];
  /** Lakes absent from the modern sources, drawn from the named historical evidence, with their surface where known. */
  /** Rivers Natural Earth draws that did not run in 1490, erased inside each ring (Fucino had no outlet before Claudius's tunnel was reopened in 1855). */
  noRivers?: { name: string; source: string; ring: [number, number][] }[];
  historic: { name: string; source: string; surfaceMetres?: number; ring: [number, number][] }[];
}

export interface LakeProps {
  id: string;
  /** "" when the source has none. */
  name: string;
  km2: number;
  /** A hand-kept lake stays at the finest detail even when it is below the general 50 km² cutoff. */
  authored?: boolean;
}

export interface RiverProps {
  name: string;
  /** Natural Earth's scale rank: 0 for the greatest rivers, 12 for brooks. */
  rank: number;
  /** Stroke weight: grows downstream, about 0.15 to 2. */
  w: number;
}

interface SourceProps {
  name?: string | null;
  name_en?: string | null;
  featurecla?: string | null;
  scalerank?: number | null;
  strokeweig?: number | null;
  ne_id?: number | null;
}

const LAKE_WORD = /\b(lake|lac|lago|laguna|lagoon|sea|reservoir|loch|lough|bay|channel|river|sound|pond)\b|järvi|jaure|sjön|sjøen|vatn|vatnet|fjorden|see$|ozero|jezero|göl|gölü|nuur|nur$|\bhu$|\bco$/i;

/** "Lake Eğirdir" for Eğirdir; names that already say lake (Great Bear Lake, Pyhäjärvi) stay as they are. */
export function lakeName(name: string, nameEn: string): string {
  const en = nameEn || name;
  if (!en) return "";
  if (LAKE_WORD.test(en)) return en;
  if (/\b(Lake|Sea|Reservoir|Lagoon)\b/.test(name)) return name;
  return `Lake ${en}`;
}

async function read<G extends Shape | Line>(path: string, fields: string): Promise<Feature<G, SourceProps>[]> {
  const out = await mapshaper.applyCommands(`-i "${path}" -filter-fields ${fields} -o format=geojson out.json`);
  return (JSON.parse(String(out["out.json"])) as FeatureCollection<G | null, SourceProps>).features.filter(
    (f): f is Feature<G, SourceProps> => f.geometry !== null,
  );
}

/** Whether a lake's interior lies in one of `others`. */
const insideAny = (lake: Feature<Shape>, others: Feature<Shape>[]) => {
  const at = interiorPoint(polygonsOf(lake.geometry)[0]!);
  return others.some((o) => containsPoint(o.geometry, at));
};

/** A name that says the lake is a dam's: "Presa Miguel Hidalgo", "Koka Reservoir". */
const RESERVOIR_NAME = /\b(reservoir|presa|embalse|barrage|vodokhranilishche)\b/i;

/** The lakes to draw, before cutting to land: historic extents first, then Natural Earth's lakes, the extra European and North American ones, and the hand-kept outlines. */
async function sourceLakes(rules: LakeRules): Promise<Feature<Shape, LakeProps>[]> {
  const isLake = (f: Feature<Shape, SourceProps>) => {
    const name = f.properties.name ?? "";
    if (rules.naturalReservoirs.includes(name)) return true;
    const dam = f.properties.featurecla === "Reservoir" || RESERVOIR_NAME.test(name) || rules.reservoirs.some((r) => containsPoint(f.geometry, r.at));
    return !dam && !rules.ignore.includes(name);
  };
  const historic = await read<Shape>(LAKES_HISTORIC, "name,ne_id");
  // Natural Earth also has parts of some lakes as lakes of their own (Georgian Bay in Lake Huron): biggest first, those are left out.
  const main = (await read<Shape>(LAKES, "name,name_en,featurecla,ne_id"))
    .filter((f) => isLake(f) && !insideAny(f, historic))
    .sort((a, b) => areaKm2(b.geometry) - areaKm2(a.geometry))
    .reduce<Feature<Shape, SourceProps>[]>((kept, f) => (insideAny(f, kept) ? kept : [...kept, f]), []);
  const kept = [...historic, ...main];
  const extra = [
    ...(await read<Shape>(LAKES_EUROPE, "name,name_en,featurecla,ne_id")),
    ...(await read<Shape>(LAKES_NORTH_AMERICA, "name,featurecla,ne_id")),
  ].filter((f) => isLake(f) && !insideAny(f, kept));
  const modern = [...kept, ...extra].map((f): Feature<Shape, LakeProps> => {
    const source = f.properties.name ?? "";
    const neId = f.properties.ne_id === undefined || f.properties.ne_id === null ? "" : `ne_id:${f.properties.ne_id}`;
    const name = rules.rename[neId] ?? rules.rename[source] ?? lakeName(source, f.properties.name_en ?? "");
    return { type: "Feature", properties: { id: "", name, km2: 0 }, geometry: f.geometry };
  });
  const authored = rules.historic.map((lake): Feature<Shape, LakeProps> => ({
    type: "Feature",
    properties: { id: "", name: lake.name, km2: 0, authored: true },
    geometry: { type: "Polygon", coordinates: [[...lake.ring, lake.ring[0]!]] },
  }));
  return [...modern, ...authored];
}

/** Canals, dug long after 1000 AD, including those Natural Earth files as rivers; the Casiquiare "canal" is a natural river. */
const isCanal = (p: { featurecla?: string | null; name?: string | null }) => p.featurecla === "Canal" || (/\bcanal\b/i.test(p.name ?? "") && !/casiquiare/i.test(p.name ?? ""));

/** Rivers from Natural Earth (canals left out: they're modern), plus the bigger extra rivers of Europe and North America. */
export async function sourceRivers(): Promise<Feature<Line, RiverProps>[]> {
  const fields = "name,name_en,featurecla,scalerank,strokeweig";
  const main = (await read<Line>(RIVERS, fields)).filter((f) => !isCanal(f.properties));
  const near = new Set<string>();
  const cell = (lon: number, lat: number) => `${Math.round(lon / SAME_RIVER_DEG)},${Math.round(lat / SAME_RIVER_DEG)}`;
  const lines = (g: Line): Position[][] => (g.type === "LineString" ? [g.coordinates] : g.coordinates);
  for (const f of main) {
    for (const line of lines(f.geometry)) {
      line.forEach(([lon, lat], i) => {
        const [plon, plat] = line[i - 1] ?? [lon!, lat!];
        const steps = Math.max(1, Math.ceil(Math.hypot(lon! - plon!, lat! - plat!) / (SAME_RIVER_DEG / 3)));
        for (let k = 0; k <= steps; k++) {
          const [x, y] = [plon! + ((lon! - plon!) * k) / steps, plat! + ((lat! - plat!) * k) / steps];
          for (const dx of [-1, 0, 1]) for (const dy of [-1, 0, 1]) near.add(cell(x + dx * SAME_RIVER_DEG, y + dy * SAME_RIVER_DEG));
        }
      });
    }
  }
  const extra = [...(await read<Line>(RIVERS_EUROPE, fields)), ...(await read<Line>(RIVERS_NORTH_AMERICA, "name,featurecla,scalerank,strokeweig"))].filter((f) => {
    if ((f.properties.scalerank ?? 99) > MAX_SUPPLEMENT_RANK || isCanal(f.properties)) return false;
    const points = lines(f.geometry).flat();
    return points.filter(([lon, lat]) => near.has(cell(lon!, lat!))).length <= points.length / 2;
  });
  return [...main, ...extra].map((f) => ({
    type: "Feature",
    properties: {
      name: f.properties.name_en || f.properties.name || "",
      rank: f.properties.scalerank ?? 12,
      w: Math.round((f.properties.strokeweig ?? 0.2) * 100) / 100,
    },
    geometry: f.geometry,
  }));
}

/**
 * Lakes cut to the land (at least MIN_LAKE_KM2 unless hand-kept), with ids (from the name, else the order), and
 * rivers cut to the land, minus the lakes they run through.
 */
export async function inlandWaters(
  land: FeatureCollection<Shape, { id: string }>,
  rules: LakeRules,
): Promise<{ lakes: FeatureCollection<Shape, LakeProps>; rivers: FeatureCollection<Line, RiverProps> }> {
  const out = await mapshaper.applyCommands(
    "-i land.json lakes.json rivers.json nowhere.json combine-files -dissolve2 target=land " +
      `-clip land target=lakes -each target=lakes "km2=Math.round(this.area / 1e6)" -filter target=lakes "km2 >= ${MIN_LAKE_KM2} || (typeof authored != 'undefined' && authored)" ` +
      "-clip land target=rivers -erase lakes target=rivers -erase nowhere target=rivers -dissolve name,rank,w target=rivers " +
      "-o format=geojson target=lakes lakes.json -o format=geojson target=rivers rivers.json",
    {
      "land.json": land,
      "lakes.json": { type: "FeatureCollection", features: await sourceLakes(rules) },
      "rivers.json": { type: "FeatureCollection", features: await sourceRivers() },
      "nowhere.json": {
        type: "FeatureCollection",
        features: (rules.noRivers ?? []).map((r): Feature<Polygon> => ({ type: "Feature", properties: {}, geometry: { type: "Polygon", coordinates: [[...r.ring, r.ring[0]!]] } })),
      },
    },
  );
  const lakes = JSON.parse(String(out["lakes.json"])) as FeatureCollection<Shape, LakeProps>;
  // Biggest first, so ids and the order of unnamed lakes don't depend on the sources' order.
  lakes.features.sort((a, b) => b.properties.km2 - a.properties.km2 || (a.properties.name < b.properties.name ? -1 : 1));
  const used = new Set<string>();
  lakes.features.forEach((f, i) => {
    const base = f.properties.name ? slug(f.properties.name) : `lake-${i + 1}`;
    let id = base;
    for (let n = 2; used.has(id); n++) id = `${base}-${n}`;
    used.add(id);
    f.properties.id = id;
  });
  // Rivers that ran only through lakes or over land the map leaves out (small islands) are cut to nothing.
  const rivers = JSON.parse(String(out["rivers.json"])) as FeatureCollection<Line | null, RiverProps>;
  return { lakes, rivers: { type: "FeatureCollection", features: rivers.features.filter((f): f is Feature<Line, RiverProps> => f.geometry !== null) } };
}

/**
 * Lake water in each region's land, km² by region, and the regions each lake lies in: the land and the lakes cut
 * into one mosaic, each piece knowing its region and its lake. (Clipping the land by all the lakes at once merged
 * lakes that touch, like Lake Huron and Georgian Bay, into one piece.)
 */
export async function lakesInRegions(
  land: FeatureCollection<Shape, { id: string }>,
  lakes: FeatureCollection<Shape, LakeProps>,
): Promise<{ km2: Map<string, number>; regions: Map<string, string[]> }> {
  const out = await mapshaper.applyCommands(
    "-i land.json lakes.json combine-files -rename-fields target=lakes lake=id -filter-fields target=lakes lake " +
      '-union target=land,lakes name=pieces -filter target=pieces "!!lake && !!id" -each target=pieces "km2=this.area / 1e6" ' +
      "-o format=json target=pieces pieces.json",
    { "land.json": land, "lakes.json": lakes },
  );
  const km2 = new Map<string, number>();
  const regions = new Map<string, Set<string>>();
  for (const piece of JSON.parse(String(out["pieces.json"])) as { id: string; lake: string; km2: number }[]) {
    km2.set(piece.id, (km2.get(piece.id) ?? 0) + piece.km2);
    // A sliver where a lake's outline crosses a border by a few metres doesn't put the lake in that region.
    if (piece.km2 >= 1) regions.set(piece.lake, (regions.get(piece.lake) ?? new Set()).add(piece.id));
  }
  return {
    km2: new Map([...km2].map(([id, v]) => [id, Math.round(v)])),
    regions: new Map([...regions].map(([id, set]) => [id, [...set].sort()])),
  };
}
