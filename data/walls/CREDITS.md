# Historical Walls of 1490 — Sources & Credits

Sources and historiographical references for each county seat's fortifications in 1490 (data/content/provinces/**, fields `walls` and `wallsSource`). Evidence from Wikidata, Wikipedia, Buringh 1500 and hand-checked surveys takes precedence over regional rules of thumb; every county's `wallsSource` states whether it rests on evidence or a regional rule.

## Datasets

- **Wikidata SPARQL fortification items (city walls Q16748868, city gates Q82117, citadels Q88291, fortified towns Q677678, kremlins Q263274, detinets Q27404, kasbahs Q89468, alcazabas Q91717, ksars Q89691, medinas Q1128906, Chinese city walls Q9306132, Free Imperial Cities Q57318, and pre-1490 fortresses/forts/defensive walls Q57831/Q1785071/Q57346/Q57821)** — Wikidata contributors (CC0 1.0). https://www.wikidata.org/
  - Use: Primary site-specific evidence near county seats, requiring pre-1490 inception dates (500-1490, or 100-499 for standing Roman city-wall circuits) or plainly medieval class/label, demolition >= 1490, and tight distance (<= 4 km, or <= 12 km with place-name match); excludes ancient ruins and rural ksar upgrades
- **English and Italian Wikipedia articles (introductory extracts verified by coordinates, and hand-checked seat articles)** — Wikipedia contributors (CC BY-SA 4.0). https://en.wikipedia.org/
  - Use: Site-specific wall and citadel attestations where Wikidata lacks a separate fortification item
- **European urban population, 700-2000 (Buringh 2021)** — Eltjo Buringh, DANS (CC0 1.0). https://doi.org/10.17026/dans-xzy-u62q
  - Use: 1500 urban population figures across Europe (data/raw/places/buringh-eup.tab), matched by place name (within 35 km) or exact seat coincidence (<= 2.5 km), used to distinguish major stone-walled cities (level 2) from smaller walled towns (level 1)
- **Portolan P-58 Italian town surveys (data/map/towns-1490.json)** — Portolan project (citing OpenStreetMap ODbL, Wikipedia CC BY-SA 4.0, Treccani) (Project content / ODbL / CC BY-SA 4.0). data/map/towns-1490.json
  - Use: Authoritative 1490 Italian citadel list (Milan, Pavia, Verona, Turin, Pisa, Ferrara, Mantua, Padua, Genoa, Naples) and Florence's lack of a citadel in 1490

## Regional Rules of Thumb

- **Italy:** Nearly every Italian seat audited individually by name; communal seats and terre murate walled (1), major cities and bishoprics with full stone circuits (2), P-58 citadels plus Rome (3), Venice and sparse pastoral/Alpine districts unwalled (0).
  - Reference: Aldo A. Settia, Proteggere e dominare: Fortificazioni e popolamento nell'Italia medievale (1999); Gina Fasoli, Città e castelli; data/places/REVIEW.md
- **Holy Roman Empire, Low Countries, Bohemia, Switzerland, Poland & Hungary:** Towns with town rights (Stadtrecht) normally walled (1); Free Imperial Cities, electoral/duchy capitals and major urban centres (>= 10k in Buringh 1500) with stone circuits (2); rural/sparse districts unwalled (0).
  - Reference: Eberhard Isenmann, Die deutsche Stadt im Mittelalter 1150-1550 (2012); Edith Ennen, Die europäische Stadt des Mittelalters
- **France, England, Scotland, Ireland, Iberia & Scandinavia:** Chartered French, Iberian and Low Countries towns commonly walled (1-2); England had fewer walled towns outside ancient boroughs and Welsh/Scottish marches; Gaelic Ireland and rural Scandinavia largely unwalled apart from Norse/royal coastal boroughs and frontier forts.
  - Reference: David Nicholas, The Later Medieval City 1300-1500 (1997); Oliver Creighton & Robert Higham, Medieval Town Walls (2005); James D. Tracy (ed.), City Walls (2000)
- **Rus', Lithuania, Baltic & Balkans:** Major Russian and Lithuanian seats had timber-and-earth ostrog/detinets circuits (1) or stone kremlins (2-3); Livonian/Teutonic towns walled (1-2); sparsely settled northern forests and steppe frontiers unwalled (0).
  - Reference: James D. Tracy (ed.), City Walls (2000); Janet Martin, Medieval Russia 980-1584
- **Ottoman Anatolia and Balkans:** Under Ottoman peace (Pax Ottomanica), small or new interior Anatolian and Balkan market towns were generally unwalled (0), while standing Byzantine, Seljuk, beylik, Serbian, Bulgarian, Venetian and Hospitaller stone circuits and Danube/maritime frontier fortresses remained walled and garrisoned (1-3).
  - Reference: Suraiya Faroqhi, Towns and Townsmen of Ottoman Anatolia (1984); Halil İnalcık, The Ottoman Empire: The Classical Age
- **Persia, Iraq, Levant, Caucasus & Transoxiana:** Urban seats and oasis capitals walled with mudbrick or stone circuits (1-2); sparse desert, steppe and high mountain districts unwalled (0).
  - Reference: James D. Tracy (ed.), City Walls (2000); R. D. McChesney, Central Asia
- **Maghreb and Egypt:** Urban medinas and coastal ports walled in rammed earth or stone (1-2); Saharan oases, steppe, mountain and rural tribal interiors unwalled (0), with village ksour not upgraded to city walls.
  - Reference: André Raymond, Arab Cities in the Ottoman Period; Amira K. Bennison, The Almoravid and Almohad Empires
- **Sub-Saharan Africa:** Most regions unwalled (0), including pastoral Horn of Africa/Adal lands (Harar walled only 1551-68), with attested exceptions for Hausa walled cities (birni), Bornu's Birni Ngazargamu (1472-84) and Sao towns, Benin's earthworks (iya), Yoruba walled towns, Swahili stone towns, Sahelian trade capitals, and Zimbabwe/Torwa stone enclosures.
  - Reference: Graham Connah, African Civilizations (2016); James D. Tracy (ed.), City Walls (2000)
- **Ming China, Joseon Korea & Đại Việt:** Ming prefectural and county seats systematically walled in rammed earth or brick (1, major prefectural/provincial seats 2, imperial capitals 3), excluding unwalled market towns (zhen, e.g. Jingdezhen), late-walled towns (Shanghai 1553), Lijiang, and peripheral steppe/tropical/Jurchen frontiers (0); Joseon eupseong county fortresses walled along coasts and major seats (1-2); Dai Viet capitals walled (1-2), peripheral highland seats unwalled (0).
  - Reference: Sen-dou Chang, 'The Morphology of Walled Capitals' in Skinner (ed.), The City in Late Imperial China (1977); James D. Tracy (ed.), City Walls (2000)
- **Sengoku Japan (1490):** Japanese cities in 1490 were unwalled (0) — defensive architecture centred on hill castles (yamajiro) rather than urban enceintes, prior to late-16th-century stone castle towns.
  - Reference: Stephen Turnbull, Japanese Castles 1540-1640; Mary Elizabeth Berry, The Culture of Civil War in Kyoto
- **India, Deccan, Mainland & Maritime Southeast Asia:** Major Indian sultanate and Rajput capitals and fort cities walled (1-3), rural districts unwalled (0); mainland SE Asian capitals and major muang had earthen/brick ramparts and moats (1-2), rural/island settlements mostly open (0).
  - Reference: Konstantin Nossov, Indian Castles 1206-1526 (2006); Anthony Reid, Southeast Asia in the Age of Commerce (1988)
- **North and South America:** Mesoamerican and Andean cities were generally unwalled (0), with exceptions for specific fortresses (Cusco/Sacsayhuamán), Maya walled towns, and palisaded Iroquoian/Mississippian villages (1).
  - Reference: Ross Hassig, Aztec Warfare (1988); Terence N. D'Altroy, The Incas (2014); James D. Tracy (ed.), City Walls (2000)
- **Oceania:** Aotearoa (North Island and northern South Island) Māori pā fortified earthwork-and-palisade settlements (1); Australia, Melanesia and Polynesia unwalled (0).
  - Reference: Atholl Anderson, Judith Binney & Aroha Harris, Tangata Whenua (2014)
- **Nomadic steppe, Arctic, desert and stateless lands:** No city walls (0), except where specific attested fortified settlements exist (e.g., Māori pā, Great Zimbabwe, certain Saharan ksour).
  - Reference: Historical consensus: pastoral nomadic societies and stateless regions did not maintain urban wall circuits.
