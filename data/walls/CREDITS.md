# Historical Walls of 1490 — Sources & Credits

Sources for each county seat's fortifications in 1490 (data/content/provinces/**, fields `walls` and `wallsSource`). Every walled seat rests strictly on site-specific evidence (curated surveys, Wikidata fortification items dated before 1490 or plainly medieval, or coordinate-verified Wikipedia articles); counties without site-specific evidence are left unwalled (`walls: 0`, `wallsSource: "none found yet"`).

## Datasets

- **Wikidata SPARQL fortification items (city walls Q16748868, city gates Q82117, citadels Q88291, fortified towns Q677678, kremlins Q263274, detinets Q27404, kasbahs Q89468, alcazabas Q91717, ksars Q89691, medinas Q1128906, Chinese city walls Q9306132, and pre-1490 fortresses/forts/defensive walls Q57831/Q1785071/Q57346/Q57821)** — Wikidata contributors (CC0 1.0). https://www.wikidata.org/
  - Use: Primary site-specific evidence near county seats, requiring pre-1490 inception dates (500-1490, or 100-499 for standing Roman city-wall circuits) or plainly medieval class/label, demolition >= 1490, and tight distance (<= 4 km, or <= 12 km with place-name match); excludes ancient ruins and rural village ksour
- **English, Italian, German and Turkish Wikipedia articles (introductory extracts verified by coordinates, and hand-checked seat articles)** — Wikipedia contributors (CC BY-SA 4.0). https://en.wikipedia.org/
  - Use: Site-specific pre-1490 wall and citadel attestations in curated surveys and coordinate-verified seat articles
- **Portolan P-58 Italian town surveys (data/map/towns-1490.json)** — Portolan project (citing OpenStreetMap ODbL, Wikipedia CC BY-SA 4.0, Treccani) (Project content / ODbL / CC BY-SA 4.0). data/map/towns-1490.json
  - Use: Authoritative 1490 Italian citadel list (Milan, Pavia, Verona, Turin, Pisa, Ferrara, Mantua, Padua, Genoa, Naples) and Florence's lack of a citadel in 1490
