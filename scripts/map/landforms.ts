// Named landforms for the map: mountain ranges, deserts, plateaus, plains, basins and the like (Natural Earth's
// geography regions; its islands and island groups name places instead, see places.ts), and peaks with their
// height. Label points only: the relief itself comes from the terrain rasters.

import type { FeatureCollection, MultiPolygon, Point, Polygon } from "geojson";
import mapshaper from "mapshaper";
import type { LandformKind, MapLandform } from "./meta.ts";
import { labelPoint, mainAxis } from "./label.ts";
import { GEO_REGIONS, PEAKS } from "./paths.ts";

const KINDS: Record<string, LandformKind> = {
  "Range/mtn": "range",
  Foothills: "range",
  Desert: "desert",
  Plateau: "plateau",
  Plain: "plain",
  Basin: "basin",
  Lowland: "lowland",
  Valley: "valley",
  Gorge: "valley",
  Delta: "delta",
  Wetlands: "wetland",
  Tundra: "tundra",
  Depression: "depression",
  Peninsula: "peninsula",
  "Pen/cape": "peninsula",
  Geoarea: "area",
};

export async function landforms(): Promise<MapLandform[]> {
  const polys = await mapshaper.applyCommands(`-i "${GEO_REGIONS}" -filter-fields FEATURECLA,NAME,NAME_EN,SCALERANK -o format=geojson out.json`);
  const areas = (
    JSON.parse(String(polys["out.json"])) as FeatureCollection<Polygon | MultiPolygon | null, { FEATURECLA: string; NAME: string; NAME_EN: string | null; SCALERANK: number }>
  ).features.flatMap((f): MapLandform[] => {
    const kind = KINDS[f.properties.FEATURECLA];
    const name = f.properties.NAME_EN || f.properties.NAME;
    if (!kind || !name || !f.geometry || f.properties.SCALERANK > 10) return [];
    return [{ name, kind, label: labelPoint(f.geometry), rank: f.properties.SCALERANK, ...mainAxis(f.geometry) }];
  });
  const points = await mapshaper.applyCommands(`-i "${PEAKS}" -filter "featurecla === 'mountain'" -filter-fields name,name_en,scalerank,elevation -o format=geojson out.json`);
  const peaks = (
    JSON.parse(String(points["out.json"])) as FeatureCollection<Point | null, { name: string; name_en: string | null; scalerank: number; elevation: number }>
  ).features.flatMap((f): MapLandform[] => {
    const name = f.properties.name_en || f.properties.name;
    if (!name || !f.geometry) return [];
    const [lon, lat] = f.geometry.coordinates;
    const round = (v: number) => Math.round(v * 100) / 100;
    return [{ name, kind: "peak", label: [round(lon!), round(lat!)], rank: f.properties.scalerank, elevation: Math.round(f.properties.elevation) }];
  });
  // Most prominent first: the renderer labels in this order, so a big name wins over a small one it would overlap.
  return [...areas, ...peaks].sort((a, b) => a.rank - b.rank || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
}
