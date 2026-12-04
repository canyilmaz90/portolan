# Credits

The places of 1490 (`places.bin.zst`), made by `npm run places:build` from:

- GeoNames gazetteer, Italy (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); where the places are: every populated place in the Italian counties
- GeoNames gazetteer, France (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); Corsica and Nice
- GeoNames gazetteer, Switzerland (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); Ticino and the Alpine valleys our Italian counties take in
- GeoNames gazetteer, Slovenia (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the Karst and the coast of Istria
- GeoNames gazetteer, Croatia (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); Istria
- GeoNames gazetteer, San Marino (dump of 28 November 2026): [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); San Marino's castelli
- European urban population, 700-2000 (Buringh 2021), the tab-separated table: [Eltjo Buringh, DANS](https://doi.org/10.17026/dans-xzy-u62q), [CC0](https://creativecommons.org/publicdomain/zero/1.0/); how many people the larger places had in 1500
- Wikidata fortification items (city walls Q16748868, city gates Q82117, fortified towns Q677678, citadels Q88291, fortresses Q57831, defensive walls Q57346, castles Q23413): [Wikidata contributors](https://www.wikidata.org/), [CC0](https://creativecommons.org/publicdomain/zero/1.0/); each Italian small town's fortifications standing in 1490 (fetched by npm run places:walls)
- Italian, French and English Wikipedia town articles (Storia, Architetture militari and Mura di ... sections): [Wikipedia contributors](https://it.wikipedia.org/), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); each Italian small town's fortifications standing in 1490, dates of construction and demolition (fetched by npm run places:walls)

GeoNames' places are filtered (modern and non-settlement names left out), matched to the counties, moved up to two
kilometres off water and slopes, and ranked; the positions and names in `places.bin.zst` are derived from them.

and from the hand-kept decisions in `data/places/places-1490.json` (Eubel's sees of 1490, later foundations, names
of 1490, ranks, sizes and per-town fortifications of 1490, each with its source) and `data/places/marshes-1490.json`.
