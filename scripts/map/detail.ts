// Detail levels of the map geometry, shared by the build (scripts/map/build.ts) and the renderer. The renderer
// draws the finest loaded level whose `from` scale (screen px per map unit) the camera has reached; the build
// simplifies each level to about a pixel at the scale where the next level takes over. Coarsest first: it's
// the one loaded before the first paint.

export const DETAIL_LEVELS = [
  { name: "lo", from: 0 },
  { name: "mid", from: 0.8 },
  { name: "hi", from: 2.5 },
  { name: "max", from: 8 },
] as const;

export type DetailName = (typeof DETAIL_LEVELS)[number]["name"];

/** The camera's closest zoom. */
export const MAX_SCALE = 250;
/** The zoom the finest level is simplified for: Natural Earth's 10 m lines hold no finer detail than it shows. */
export const FINEST_SCALE = 100;
