# Credits

The roads of 1490 (`roads.bin.zst`), made by `npm run roads:build` from:

- A High-Resolution Dataset of Roads of the Roman Empire: Itiner-e static version 2024: [Pau de Soto, Adam Pažout, Tom Brughmans, Peter Vahlstrup and others](https://doi.org/10.5281/zenodo.17122148), 1.3 (Zenodo record 17122148, 15 September 2025); [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the courses of the roads of the Roman Empire in Europe, the skeleton of the great roads still in use in 1490.

Itiner-e's courses are grouped by their own name, rank and certainty; only the roads with a point in Europe are
kept, and each line is simplified to a quarter of a map pixel in the map's own projection (Miller cylindrical,
8192 x 4096). The great roads of 1490, their names, courses by towns and the evidence they were still in use in
1490 are chosen by hand in `data/map/roads-1490.json`.

The courses Itiner-e lacks (the medieval pilgrimage and trade roads, and the last stretches of the named roads)
are drawn by hand in `data/map/roads-1490.json` and walked over the terrain the game already uses
(`godot/data/terrain/height.i16.zst`) by a least-cost path that keeps to the valleys and away from the steep
slopes; those stretches are marked `hand` in the file. The terrain's own sources are credited in
`scripts/terrain/sources.json`.
