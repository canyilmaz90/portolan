# The hand review of the towns of 1490 (updated 2 December 2026)

What `places-1490.json` rests on, and what is still unchecked. `npm run places:review` prints every county's towns
against their evidence and the best candidates passed over.

## Checked

- **Widened region (167 counties, 459 towns, 7,717 villages):** widened `ITALY` in `settlements.gd` and `region.ts`
  to take in the Marche coast (`urbino`, `ancona`, `fermo`), Trieste (`trieste`) and Istria (`koper`, `pazin`,
  `porec`, `pula`), while leaving Dalmatia out. Added Trieste, Pola and Pedena (Pićan) to Eubel's sees, 1490 names
  for Istria (`Pirano`, `Rovigno`, `Cittanova`, `Umago`, `Pedena`, `Montona`, `Pinguente`, `Albona`, `Dignano`) and
  `Casteldurante` (Urbania), Loreto as a pilgrimage town, Fabriano, Tolentino, Cingoli, Sant'Elpidio a Mare,
  Amandola, Montegiorgio, Ripatransone, Atessa, Guardiagrele, Giulianova, Celano and Tagliacozzo.
- **Evidence-only town rule (no county crowded):** removed the area-based `openKm2 / TOWN_AREA` quota and stopped
  promoting bare modern comuni (`PPLA3`) to towns. Every town now rests on historical evidence (Buringh 1500, Eubel's
  sees of 1490, or an attested walled town / *terra murata* / *borgo* in `places-1490.json`). Sparse counties
  (Maremma, Sila, high Apennines, Sardinia, Corsica) stay sparse; dense counties in the south and Sicily were
  cleaned of Buringh-imputed modern suburbs, tiny village sees, later feudal foundations and misplaced Buringh points
  (`Carrara` in Imperia, `Castelvetrano` in Madonie, `Iglesias` in Oristano, `Avellino` in Salerno, `Sezze` in Sora,
  `Cerreto Sannita` in Avellino, `Francavilla` in Taranto, `Caltabellotta` in Catania, `Oristano` in Alessandria,
  `Mazzara` in Taormina, `Putignano` in Taranto).
- **Non-touching town spacing:** relaxed town-to-town gaps from `reach + reach` (~8.5 km) to `built + built + 0.6`
  layout units (~4.4 km for small towns), so real neighbours stand without touching (`Poggibonsi` beside `Colle di
  Val d'Elsa`, `San Miniato` beside `Val d'Elsa`'s seat at Empoli, `Loreto` beside `Recanati`, `Modica` beside
  `Ragusa`, `San Giovanni Valdarno` beside `Montevarchi`, `Caravaggio` beside `Treviglio`). `Mestre` beside Venice
  and `Fiesole` beside Florence still stay out because their drawn towns would touch the great city's walls/outskirts.
- **Later foundations** (129 entries): the 1930s reclamation towns, Sicily's feudal new towns of 1507–1762 (including
  Menfi, Belpasso, Bronte, Raffadali, Ravanusa), modern Marche coastal towns (`Porto Sant'Elpidio`, `Falconara
  Marittima`, `Porto Recanati`), Bourbon and Savoy colonies, Sabbioneta, Palmanova, Terra del Sole, Porto Azzurro,
  Portoferraio, Porto-Vecchio, and the post-1604 Po delta.
- **The look:** before/after sheets of the Marche, Abruzzo, Istria and Tuscany with relief, rivers, marshes and
  counties; before/after Godot renders of Ancona, Urbino and Fermo.

## Not checked, or uncertain

- **The fixes' sources:** ranks and dates come from Treccani, Repetti, Chittolini and Ginatempo–Sandri as known, not
  from a page-by-page audit of every county. A historian's pass would still refine small towns in Piedmont, Lombardy
  and Sicily.
- **Villages are not reviewed**, only filtered: a modern place may slip in where GeoNames calls it a commune.
- **The marshes** are coarse polygons drawn from the reclamation histories, not traced from Leonardo's, Danti's or
  Magini's maps.
- **Content's seats** that do not stand at their namesake: `urbino`'s county seat sits at Pesaro `[12.91, 43.91]`
  (so `urbino` county renders as a coastal town at Pesaro and inland Urbino appears as a town inside it),
  `valdelsa`'s at Empoli, `massa-carrara`'s at Carrara, `mugello`'s at Borgo San Lorenzo, `amiata`'s at Pitigliano,
  `gorizia`'s on the lagoon at Grado (`shore = -0.07`), `alessandria`'s at Tortona, `sartene`'s at Bonifacio,
  `cilento`'s at Sala Consilina, `sulcis`' at Iglesias, and `nova-gorica` (founded 1947).
- **Beyond the region:** Alpine counties north of 46.2° (Carnia, Valtellina, South Tyrol) and Dalmatia remain outside
  `settlements.gd`'s `ITALY`.
