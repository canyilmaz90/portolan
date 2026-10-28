// The terrain tile pyramid, written by its build (scripts/terrain/build.ts) and read by the map build's terrain stats
// (terrain-stats.ts); learn-cc's ground layer drew it, and step 4 turns it into Godot's terrain. Tiles are
// equirectangular (plain lon/lat grids). The finest level is the sources' own grid: 21600 x 10800 pixels, a minute of arc each
// (about 1.85 km at the equator). Each coarser level halves it, down to the whole world in two tiles.

/** Pixels along a tile's side; the finest level is 32 x 16 of them. */
export const TILE_PX = 675;
/** Levels 0 (two tiles) to 4 (the sources' own resolution). */
export const TERRAIN_LEVELS = 5;

export type TerrainLayer = "color" | "relief" | "height" | "cover" | "depth";

/**
 * - color: Natural Earth II, land cover with shaded relief (the terrain map);
 * - relief: Natural Earth's grey shaded relief (under the political map's colors);
 * - height: ETOPO 2022 land elevation, for the 3D close-up;
 * - cover: what grows there, from Copernicus land cover (forests, conifers, fields), for the 3D close-up: see COVER;
 * - depth: ETOPO 2022 depth below sea level, for the terrain map's sea: shallows, shelves and deeps.
 */
export const TERRAIN_LAYERS: readonly TerrainLayer[] = ["color", "relief", "height", "cover", "depth"];
/**
 * Levels each layer has, from 0. Heights go down to the finest: the 3D close-up's mountains need every kilometre.
 * Cover stops at level 3 (about 3.7 km a pixel): trees are placed by its shares, at random, and finer cover would
 * be most of the pyramid's bytes. Depth stops there too: the sea floor's broad shelves and deeps color the sea, and
 * the map's own coastline draws the narrow shallows along it.
 */
export const LAYER_LEVELS: Readonly<Record<TerrainLayer, number>> = { color: TERRAIN_LEVELS, relief: TERRAIN_LEVELS, height: TERRAIN_LEVELS, cover: 4, depth: 4 };
export const HEIGHT_LEVELS = LAYER_LEVELS.height;

/**
 * The cover layer's channels, each 0 to 255: red, the share of the land under trees (open forest counting half);
 * green, the share under crops; blue, 0 at sea, else COVER_LAND plus the conifers' share of the trees, scaled to
 * the rest of the range (mixed forest counting half).
 */
export const COVER_LAND = 64;
/** Heights are stored as sqrt(h / MAX_HEIGHT_M) in 8 bits: fine steps in lowlands, coarse ones on peaks. */
export const MAX_HEIGHT_M = 8848;
/** Depths likewise as sqrt(d / MAX_DEPTH_M): fine steps in the shallows; the abyss below it is all one. */
export const MAX_DEPTH_M = 6000;

/** Degrees a tile spans at a level, in both longitude and latitude. */
export const tileDegrees = (level: number): number => 180 / 2 ** level;

/** Tile columns and rows at a level. */
export const tileGrid = (level: number): { cols: number; rows: number } => ({ cols: 2 ** (level + 1), rows: 2 ** level });

/** The tiles that exist (all-sea tiles are left out at the finer levels, all-land ones for depth), per layer and level, as "x-y" keys. */
export interface TerrainIndex {
  tilePx: number;
  layers: Record<TerrainLayer, string[][]>;
}

export const tileUrl = (layer: TerrainLayer, level: number, x: number, y: number): string => `terrain/${layer}/${level}/${x}-${y}.webp`;

/** Metres above sea level from a height tile's 8-bit value. */
export const decodeHeight = (v: number): number => (v / 255) ** 2 * MAX_HEIGHT_M;
/** The 8-bit value for metres above sea level (below sea level counts as 0). */
export const encodeHeight = (m: number): number => Math.round(Math.sqrt(Math.min(1, Math.max(0, m) / MAX_HEIGHT_M)) * 255);
/** The 8-bit value for metres below sea level (land counts as 0). */
export const encodeDepth = (m: number): number => Math.round(Math.sqrt(Math.min(1, Math.max(0, m) / MAX_DEPTH_M)) * 255);
