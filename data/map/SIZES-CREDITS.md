# Town Sizes of 1490 — Sources & Licences

Data in `data/map/sizes-1490.json` records the size of Italy's 181 county seats and 459 small towns as they stood in 1490, strictly from historical evidence (zero game rules or county population figures). Entries follow a strict three-tier priority: `measured` (real 1490 walled area / circuit / outline), `population` (historical c. 1490 town population or hearth count), and `estimate` (explicitly marked fallback method where neither is attested).

## Datasets & Structured Sources

| Source | Scope | Licence |
|---|---|---|
| **OpenStreetMap** (`https://www.openstreetmap.org/copyright`) | Pre-1490 `barrier=city_wall`, `historic=citywalls`, and `historic=city_gate` geometries (including hand-surveyed outlines in `data/map/towns-1490.json`) | **ODbL 1.0** |
| **Wikipedia** (`it.wikipedia.org`, `en.wikipedia.org`) | `Mura di ...` articles and town histories: circuit lengths, walled areas, the dates of the walls, and the few early counts they quote | **CC BY-SA 4.0** |
| **Wikidata** (`https://www.wikidata.org/`) | City wall items (`Q16748868`, `Q57346`) with length and area, fetched to cross-check; no entry rests on them alone | **CC0 1.0 Universal** |
| **Eltjo Buringh** (2021), *The Population of European Cities from 700 to 2000: Social and Economic History* (DANS Data Station; `data/raw/places/buringh-eup.tab`) | 1500 and 1400 urban population figures (sourced Bairoch / Russell / Lexikon des Mittelalters entries distinguished from imputed estimates) | **CC0 1.0 (DANS)** |
| **Conrad Eubel**, *Hierarchia catholica medii aevi*, vol. II, 1431–1503 (Münster, 1914), through `data/places/places-1490.json` | Sees standing in 1490 (only to size the small towns left as `estimate`) | **Public Domain** |

## Literature the entries cite (through the compilations above, or through it.wikipedia)

- **Paul Bairoch, Jean Batou & Pierre Chèvre**, *La population des villes européennes de 800 à 1850* (Geneva: Droz, 1988): the 1500 figures Buringh marks as sourced ("Bai").
- **J. C. Russell**, *Medieval Regions and their Cities* (Newton Abbot, 1972) and *Late Ancient and Medieval Population* (1958): walled areas in hectares, as quoted in Buringh's source notes (Verona 1471, Orvieto, Pisa, Pistoia, Arezzo, Taranto, Venice).
- **Lexikon des Mittelalters** (Munich, 1977-99): figures quoted in Buringh's source notes (Verona 1502, Vicenza, Sassari, Rimini, Gaeta, Modena).
- **David Herlihy**, *Pistoia nel Medioevo e nel Rinascimento* (Florence, 1972), cited by it.wikipedia «Mura di Pistoia»; **Herlihy & Klapisch-Zuber**, *Les Toscans et leurs familles* (1978), for Florence's catasto of 1427 (note only).
- **Anglico de Grimoard**, *Descriptio provinciae Romandiolae* (1371), as quoted by it.wikipedia for Cesena and Forlì (notes only).
- **Kingdom of Naples, numerazioni dei fuochi** (1443, 1475, 1499 for Trani) and **Lorenzo Giustiniani**, *Dizionario geografico-ragionato del Regno di Napoli* (1797-1805; 1532 hearths for Lagonegro), as quoted by it.wikipedia; hearths times 4.5.
- **it.wikipedia and en.wikipedia** town and wall articles, each named in its entry's `source` (CC BY-SA 4.0).

Ginatempo & Sandri (1990), Beloch and Malanima's city tables could not be reached online for this pass; no entry rests on them. Where only Buringh's *imputed* figure exists (his interpolation, not a count), the entry is an `estimate`, never a `population`.

Entries marked `hand: true` were audited town by town (P-62, December 2026): every OSM wall ring was checked against the date of the walls, and rings of walls built after 1490 were rejected (La Spezia, Ferrara's Addizione Erculea, Lucca, Treviso, Bergamo, Padua, Verona, Urbino, Crotone, Grosseto, Pula, Peschiera, Orbetello and others: see each entry's note).

## Summary Counts

- **County seats (181):** 23 measured, 54 population, 104 estimate
- **Small towns (459):** 36 measured, 30 population, 393 estimate
- **Total (640):** 59 measured, 84 population, 497 estimate
