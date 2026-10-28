// data/content/ as the content checks against the map read it. crates/content compiles and validates the content
// (its schema and references); this is only a light, typed view of the same files for checking it against the map.

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { CONTENT_DIR } from "../map/paths.ts";

export interface Place {
  id: string;
  lonLat: [number, number];
}
export interface Town extends Place {
  port?: boolean;
  resources?: { id: string }[];
}
export interface County {
  id: string;
  name: string;
  towns: Town[];
  landmarks?: Place[];
}
export interface Province {
  id: string;
  name: string;
  holder: string | null;
  counties: County[];
}
export interface Nation {
  id: string;
  name: string;
  color: string;
  flag?: unknown;
  capital: string;
  overlord?: string;
  playable?: boolean;
}

/** The content, indexed by id, with sorted id lists as the sim has them. */
export interface Content {
  provinceIds: string[];
  provinces: Record<string, Province>;
  countyIds: string[];
  counties: Record<string, County & { province: string }>;
  townIds: string[];
  towns: Record<string, Town>;
  nationIds: string[];
  nations: Record<string, Nation>;
  buildingIds: string[];
  buildings: Record<string, { produces?: { resource: string } }>;
  resourceIds: string[];
}

/** Every content file, by its path under data/content/ ("provinces/asia/aydin.json"). */
export function readContentFiles(dir = CONTENT_DIR): Record<string, unknown> {
  const files: Record<string, unknown> = {};
  for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith(".json")) continue;
    const path = join(entry.parentPath, entry.name);
    files[relative(dir, path).split("\\").join("/")] = JSON.parse(readFileSync(path, "utf8"));
  }
  return files;
}

export function contentOf(files: Readonly<Record<string, unknown>>): Content {
  const under = <T>(dir: string): T[] =>
    Object.keys(files)
      .filter((path) => path.startsWith(`${dir}/`))
      .map((path) => files[path] as T);
  const byId = <T extends { id: string }>(items: T[]): Record<string, T> => Object.fromEntries(items.map((x) => [x.id, x]));
  const sorted = (o: object) => Object.keys(o).sort();
  const provinces = byId(under<Province>("provinces"));
  const counties = byId(Object.values(provinces).flatMap((p) => p.counties.map((c) => ({ ...c, province: p.id }))));
  const towns = byId(Object.values(counties).flatMap((c) => c.towns));
  const nations = byId(under<Nation>("nations"));
  const buildings = byId((files["buildings.json"] ?? []) as { id: string; produces?: { resource: string } }[]);
  const resources = byId((files["resources.json"] ?? []) as { id: string }[]);
  return {
    provinceIds: sorted(provinces),
    provinces,
    countyIds: sorted(counties),
    counties,
    townIds: sorted(towns),
    towns,
    nationIds: sorted(nations),
    nations,
    buildingIds: sorted(buildings),
    buildings,
    resourceIds: sorted(resources),
  };
}

export function loadContent(dir = CONTENT_DIR): Content {
  return contentOf(readContentFiles(dir));
}
