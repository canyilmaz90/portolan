// Shape of build/map/meta.json: written by scripts/map/build.ts, read by the pipeline's scripts and export.ts
// (and later compiled into sim content). Points are [lon, lat] in degrees.
//
// A sea zone is all the sea nearest its seed. A coastal region owns the part of it near its coast ("coastal
// waters", the topology's `waters` layer: one piece per region and zone, `id` the region and `sea` the zone);
// the rest is open sea (the `seas` layer). Coastal waters say who owns the water, the zone which sea it is.

export type Continent = "africa" | "antarctica" | "asia" | "europe" | "north-america" | "oceania" | "south-america";

export interface MapNeighbor {
  id: string;
  /** Distance between label points, in km. */
  km: number;
  /** Set when the link crosses water (from data/map/adjacency-overrides.json). */
  strait?: string;
}

export interface MapRegion {
  id: string;
  name: string;
  continent: Continent;
  /**
   * False for land drawn on the map but outside the game (Antarctica, small remote islands): never owned, no
   * coastal waters.
   */
  playable: boolean;
  /** Land area only: no lakes. */
  areaKm2: number;
  /** Interior point of the land for the label, [lon, lat]. */
  label: [number, number];
  /** Regions sharing a land border (or a strait). */
  neighbors: MapNeighbor[];
  /** Whether the region has coastal waters. */
  coastal: boolean;
  /** Regions whose coast or coastal waters touch this region's coastal waters. */
  waterNeighbors: MapNeighbor[];
  /** Sea zones its coast is on or its coastal waters lie in. */
  seas: string[];
}

export interface MapSea {
  id: string;
  name: string;
  label: [number, number];
  neighbors: MapNeighbor[];
  /** Regions with coast on this zone or coastal waters in it. */
  coasts: string[];
}

/** What the land is like: from the terrain tiles' heights and the map's rivers and lakes (scripts/map/terrain-stats.ts). */
export interface MapPhysical {
  /** Mean and highest elevation, metres. */
  elevation: number;
  peak: number;
  /** Standard deviation of elevation, metres: how rugged the land is (a plateau is high but smooth). */
  rugged: number;
  /** Major rivers crossing it, the greatest first. */
  rivers: string[];
  /** Named lakes in it. */
  lakes: string[];
}

/**
 * A part of a region: never owned on its own, but with its own land, resources and towns (game content). Ids are
 * unique among subregions and may repeat a region's (the province Ankara in the region Ankara).
 */
export interface MapSubregion {
  id: string;
  name: string;
  region: string;
  /** Land area: no lakes. */
  areaKm2: number;
  label: [number, number];
  /** Whether it has a coast on the sea (lakes don't count). */
  coastal: boolean;
  /** Subregions sharing a land border with it, in its region or the next. */
  neighbors: string[];
  physical: MapPhysical;
}

/** A named lake; lakes are drawn over the land, which takes in their water (region areas leave it out). */
export interface MapLake {
  id: string;
  name: string;
  label: [number, number];
  areaKm2: number;
  /** Regions whose land it lies in. */
  regions: string[];
}

export type LandformKind =
  | "range"
  | "desert"
  | "plateau"
  | "plain"
  | "basin"
  | "lowland"
  | "valley"
  | "delta"
  | "wetland"
  | "tundra"
  | "depression"
  | "peninsula"
  | "area"
  | "peak";

/** A named landform: mountain range, desert, plateau... or a peak. */
export interface MapLandform {
  name: string;
  kind: LandformKind;
  label: [number, number];
  /** Natural Earth's scale rank: the lower, the more prominent. */
  rank: number;
  /** The main axis on the map: degrees (positive turns clockwise on screen) and length in map units. Not for peaks. */
  angle?: number;
  length?: number;
  /** Peaks: height in metres. */
  elevation?: number;
}

/** A named part of a region away from its main land, like Corsica in Sardinia. */
export interface MapPlace {
  region: string;
  name: string;
  label: [number, number];
}

export interface MapMeta {
  format: 6;
  regions: MapRegion[];
  /** Only for regions whose subregions are drawn (data/map/region-map, subregion columns). */
  subregions: MapSubregion[];
  seas: MapSea[];
  places: MapPlace[];
  lakes: MapLake[];
  landforms: MapLandform[];
}
