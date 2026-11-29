import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { DetailName } from "./detail.ts";

export const ROOT = fileURLToPath(new URL("../../", import.meta.url));
export const RAW_DIR = join(ROOT, "data/raw/naturalearth");
export const shapefile = (name: string): string => join(RAW_DIR, name, `${name}.shp`);

export const ADMIN1 = shapefile("ne_10m_admin_1_states_provinces");
export const ADMIN0 = shapefile("ne_10m_admin_0_countries");
/** Named physical areas; the build uses its islands and island groups to name parts of regions, the rest as landforms. */
export const GEO_REGIONS = shapefile("ne_10m_geography_regions_polys");
/** Peaks with their height. */
export const PEAKS = shapefile("ne_10m_geography_regions_elevation_points");
export const RIVERS = shapefile("ne_10m_rivers_lake_centerlines_scale_rank");
/** More rivers for Europe and North America, down to brooks. */
export const RIVERS_EUROPE = shapefile("ne_10m_rivers_europe");
export const RIVERS_NORTH_AMERICA = shapefile("ne_10m_rivers_north_america");
export const LAKES = shapefile("ne_10m_lakes");
export const LAKES_EUROPE = shapefile("ne_10m_lakes_europe");
export const LAKES_NORTH_AMERICA = shapefile("ne_10m_lakes_north_america");
/** Lakes that have shrunk since: the Aral Sea, Lake Chad, Lop Nur, Lake Texcoco. */
export const LAKES_HISTORIC = shapefile("ne_10m_lakes_historic");

/** geoBoundaries' districts (ADM2), and the reduced copy `npm run map:districts` makes of them (districts.ts). */
export const DISTRICTS_SOURCE = shapefile("geoBoundariesCGAZ_ADM2");
/** Finer districts where the composite's are too coarse for history: Germany's Kreise, for the Holy Roman Empire. */
export const DISTRICTS_FINER: Record<string, string> = { DEU: join(RAW_DIR, "geoBoundaries-DEU-ADM3_simplified.geojson") };
export const DISTRICTS = join(ROOT, "data/raw/districts.json");
/**
 * The world in 1492 from historical-basemaps (GPL-3.0): coarse (the Holy Roman Empire is one shape), but it names
 * the native peoples. Only a hint in the gitignored units table and district lists, for whoever draws 1481.
 */
export const WORLD_1492 = join(RAW_DIR, "world_1492.geojson");
/**
 * The world in 1483 from worldhist.org's atlas, the user's chosen reference: its states' borders, coarse but
 * careful, assembled from the site's own border files into one layer (`name` per state). A local hint only, like
 * the map of 1492: never committed or shipped.
 */
export const WORLD_1483 = join(ROOT, "data/raw/worldhist-1483.geojson");

export const SOURCES = join(ROOT, "scripts/map/sources.json");
export const REGION_MAP_DIR = join(ROOT, "data/map/region-map");
/** Derived lookup table of admin-1 units (npm run map:units); gitignored like the rest of data/raw. */
export const UNITS = join(ROOT, "data/raw/units.tsv");
/** Proposed regroupings waiting to be applied (npm run map:apply); gitignored. */
export const STAGING_DIR = join(ROOT, "data/map/staging");
export const SEA_SEEDS = join(ROOT, "data/map/seazone-seeds.json");
export const ADJACENCY_OVERRIDES = join(ROOT, "data/map/adjacency-overrides.json");
/** Fixes to Natural Earth's island names (scripts/map/places.ts). */
export const PLACE_NAMES = join(ROOT, "data/map/place-names.json");
/** Historic lake outlines, which reservoirs were lakes before their dam, and lake-name fixes (scripts/map/water.ts). */
export const LAKE_RULES = join(ROOT, "data/map/lakes.json");
/** Seed points cutting a big admin-1 unit (or remote land) into subregions (scripts/map/subregions.ts). */
export const SUBREGION_SPLITS = join(ROOT, "data/map/subregion-splits.json");
/** What becomes of land far from the rest of its region (scripts/map/remote.ts). */
export const REMOTE_ISLANDS = join(ROOT, "data/map/remote-islands.json");

/** Game content: rules, buildings, nations, provinces and their counties and towns (crates/content compiles it). */
export const CONTENT_DIR = join(ROOT, "data/content");

/** The built map, gitignored: scripts/map/export.ts turns it into what Godot draws (godot/data/map/). */
export const OUT_DIR = join(ROOT, "build/map");
export const OUT_TOPO = (detail: DetailName): string => join(OUT_DIR, `world-${detail}.topo.json`);
/** Read by scripts, so it lives next to the topology. */
export const OUT_META = join(OUT_DIR, "meta.json");
