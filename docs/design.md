# Design

The source of truth for what Portolan is and how it's built. Made with the user in step 2 (28 October 2026). Read it before a structural change; update it when a structural decision changes. The roadmap is in `docs/plan.md`.

## The game

A grand strategy game on the real world map, in real time with pause, from 1 January 1490 until one nation holds the world. A realm is run the way Europa Universalis runs one: war is one tool among equals, beside the economy, trade, diplomacy, subjects and stability. The world is the one of 1490 as it was. Each nation knows only its part of it, and who can cross an ocean depends on ships and knowledge. History is likely, not certain. Its terrain is painted, in the spirit of EU5's map or Total War's campaign map, beside plain flat maps; what a nation doesn't know lies under a sailing chart of the age. Battles resolve on the map.

| Topic | Decision |
|---|---|
| Start | 1 January 1490, a single start |
| Time | Real time with pause: daily ticks at several speeds, pause at any time; open-ended, with no end date |
| Players | Single player against the AI. The sim is deterministic, so multiplayer stays possible |
| Victory | World domination: one nation controls every land county. Whether its subjects' land counts is settled with the diplomacy rules |
| Core loop | A balanced realm: economy, trade, diplomacy, subjects, stability and war each take real attention |
| Nations | The 242 states of 1490. A country is one realm with all its land, and its vassals and tributaries are subject nations inside it. Only the major countries (45) are playable |
| Unowned land | Peoples with no state live on land no one holds, named by their people. It can be explored, settled and conquered |
| Known world | Terra incognita: each nation knows its own region and the lands it dealt with in 1490. The rest is blank until explorers, ships and contact reveal it. The AI plays by the same rule |
| Economy | The nation's, on two levels: each province runs a market, and its counties contribute their people, resources, production and taxes. The nation draws its own provinces, of any size |
| People | Pops: each county's people form a few groups by culture and religion |
| Knowledge | A graph of fields shaped like modern disciplines. Each nation starts with its 1490 endowment and can grow in any direction its choices take it; new fields (engineering, chemistry, statistics, electricity...) emerge as their parents grow; no region is fated to lead |
| History | Big movements emerge from conditions; historical events add flavor and choices when their conditions hold |
| Battles | Resolved on the map over days; no tactical battle screen |
| Look | Painted terrain and plain flat maps, with a portolan chart over what a nation doesn't know; the desktop UI comes first |
| First version (v1) | Economy, war and diplomacy, plus pops and unrest, markets and trade, and seas and discovery. Rulers and heirs, and movements and events, come after it |

## The world of 1490

- **Counties** (4,650) are the smallest piece of the world (step 11, the user's call: towns are gone): what changes hands, conquered, ceded, settled or revolting one by one. Each has its seat, its people, its land's resources, a harbor if it lies on the sea, and its own buildings, walls and garrison.
- **Provinces** (1,281 in 1490) are the unit a player runs: a province's panel lists its counties, and each county builds and trains from there. Each province runs a market. They aren't independent: the economy is the nation's.
  - The nation draws its provinces as it likes, with no limit on size or shape. The whole country can be one province, every county run directly by the central government, or it can be cut into many small ones.
  - It can move a county to another of its provinces, make a new province, rename one, or choose its capital (as learn-cc did).
  - The game starts with the provinces of 1490.
  - What each layout costs comes from the systems, not from a rule (proposed): a province's capital reaches its far counties less well, and goods pay transport by distance to its market. One big province is cheap to run but loose; many small ones cost more administration but hold tighter.
- **Nations:**
  - 242 of them, grown from learn-cc's `data/content/nations/`: name, color, capital, overlord, playable or not, banner.
  - **Banners** are each nation's arms of 1490, blazoned in content (crates/content's `Arms`) with the source that attests them: armorials (Grünenberg 1483, Gelre), seals and coins for Europe; the flags 14th–15th-century portolan charts and the Book of Knowledge of All Kingdoms set over Islamic, African and Asian cities; Kashgari's tamgas for the Turkmen; the clans' mon for Japan. Where no banner of the time is known the source says "devised:" and from what, and the field takes the nation's colour, dyed down. `scripts/flags/` draws them from free heraldic figures (Wikimedia Commons, credited in `godot/ui/flags/CREDITS.md`; banners using CC BY-SA figures share that licence) and figures drawn for the game; the sim never reads them.
  - The Holy Roman Empire is one nation on its main soil; the members drawn apart (Austria, Bohemia, Brandenburg, Pomerania, the Habsburg Netherlands, Milan, the Swiss...) are its subjects. The Ottomans' vassals and tributaries (Wallachia, Moldavia, Crimea, Ragusa) are subjects too.
- **The start was 1 January 1483 until 13 November 2026** (the user's call: 1490). What changed between the two dates, in content:
  - **Land:** Tver (1485) and Vyatka (1489) are Moscow's, and Kazan its subject (the khan Moscow's army set up in 1487); Cyprus is Venice's (1489); Kilia and Akkerman are the Ottomans' (1484); Gran Canaria is Castile's (April 1483).
  - **Houses:** Tudor in England (1485), Cybo in Rome (Innocent VIII, 1484), the Habshi sultans in Bengal (1487), Saluva in Vijayanagara (1485).
  - **Left as they were:** what changed later in 1490 (the Deccan sultanates leaving the Bahmanis from May), and Tashkent, the Moghul khans' since 1485, which would stand cut off from their land on this map.
- **The borders of 1490 follow TimeMap.org's World History Atlas** (oldmapsonline.org's history map at 1490; the user's call, 14 November 2026: its states are fewer and its borders plainer than worldhist's, which the map followed before). The user's screenshots of it were read county by county (`data/map/staging/timemap-1490/`). The rules:
  - **A state the atlas draws holds the counties it covers.** So Bohemia has Moravia, Silesia and Lusatia and Austria its own lands again (the atlas does not show Matthias Corvinus's conquests); Brandenburg, Pomerania and the Habsburg Netherlands (with Luxembourg, Artois and Tournai) are nations, subjects of the Empire; Livonia is one confederation; Holstein is Denmark's; Masovia is Poland's; Lithuania reaches the Black Sea; Avignon is France's; Astrakhan, Kabarda, the Uzbek khanate and Nepal are new; the Nogai, Tibet's outer lands and the steppe follow the atlas's khanates. 23 nations hold nothing and are gone (the Livonian bishoprics, Ramazan and Dulkadir, Montferrat, Saluzzo, Lucca, Piombino, Ferrara to Modena, San Marino, Trent, Salzburg, Liège, Luxembourg, Holstein, Masovia, the Isles, Abkhazia, Guria, Kara Del, the Nogai).
  - **Granada is the whole emirate, as the atlas draws it** (the user's call), though by 1 January 1490 the war had left it only the city and the Alpujarras.
  - **Unions the atlas draws as one stay their crowns:** the Kalmar Union is Denmark and Sweden, Spain is Castile and Aragon, its Kingdom of Georgia Kartli and Samtskhe. Unions are to become a political unit of their own later, the Empire among them (its members are not exactly subjects).
  - **The Irish lordships and the Japanese daimyo stay** (the user's call), though the atlas paints Ireland English and Japan one.
  - **Ours stands where the atlas is wrong for 1 January 1490 or paints a holder over:** Roussillon and the Franche-Comté French (until 1493); Calais English; Brittany a duchy; Belgrade, Jajce and the Bosnian banates Hungary's; Venice's towns (Ravenna, Crema, Rovereto, Istria), the Aegean's islands, Rhodes and Cyprus (the atlas colours them Ottoman); Ottoman Caffa; Mecca and Ragusa, vassals the atlas paints over; Kashmir; Joseon's north; Vyborg, Memel, Warmia, Perm; and single border counties of Savoy, Milan, Genoa and the Pope (`STAY` in `plan.py` lists them all).
  - **The user's own calls:** the borders between the Ottomans, the Mamluks and the Aq Qoyunlu are the atlas's, so Cilicia (the Ramazanids' land, and Payas) and Elbistan are Ottoman, Maraş and Malatya Mamluk; the Morea is wholly Ottoman (Venice's Modon, Nauplia and Monemvasia with it); Siwa is the Mamluks'; the Wa Hills are Hsenwi's (the Shan state that borders them most; the atlas paints them Shan).
  - **The Americas' states we lacked come from the atlas,** on land no one held: the Iroquois, Wichita, Caddo, Plaquemine chiefdoms, Calusa, Hohokam, Mogollon pueblos, Hawaiʻi, Lenca, Nicarao and the Mapuche (west of the Andes only: the atlas's blob runs to the Atlantic); the Tairona on Santa Marta's coast, where they lived (the atlas's blob lies on the Sinú). Their banners are devised.
  - **Where the atlas is rougher than ours it is not followed:** Africa south of the Sahara (blobs), Arabia, Ceylon, the Maya and Shan states; in South and South-East Asia only land no one held went to the atlas's state (Assam to the Ahom, Arakan, Nepal).
  - **Smoothing:** a county that sticks into another holder's land (70% of its land border theirs) joins it; no unheld scraps are left inside a held province.
- **Unowned land:** 270 of the 1,281 provinces of 1490 belong to no state: most of North America, Siberia, Australia, and much of Africa and the Amazon. Their people are there and are named.
- **Accuracy matters to the user.** Borders are checked against several sources. Departures from the reference map are argued in learn-cc's lessons, and its open calls (Corvinus's Austrian conquests, Astrakhan in the Great Horde, the Lordship of the Isles) wait for the user.

## Systems

Each system says what v1 has. Numbers are tuned when the system is built.

### Economy

- **The economy is the nation's.** It keeps a treasury of integer money, collects taxes and tariffs, and pays for armies, fleets and buildings.
- **Counties produce.** Their people work the land's resources (each county's, with its richness) and the county's buildings. They pay taxes to the holder and give manpower.
- **Provinces trade.** Each province's market, at its capital county, buys its counties' output and sells them what they need; the farther a county, the more its goods pay to get there. Prices follow supply and demand. Market buildings raise what a market can handle.
- **Counties are state** (step 7 for towns, step 11 for counties, `crates/sim/src/counties.rs`):
  - **People and growth:** a county's people grow each month at peace and fed, faster with each building. They shrink under siege, under occupation and in hunger. A county that grows gains building slots.
  - **Buildings:** they're built in a county's slots (2 to 12 in 1490), one at a time, for money and needs (timber, stone, iron), and done after their days.
    - A province's buildings (a university, a senate) stand in its capital county.
    - Walls (three levels) take no slot.
    - The game starts with what such a place had in 1490: about half its slots, by its people, what it leads and its land.
  - **Walls and garrisons:** a walled county holds a garrison (men for each level, plus a share of its people) that fills up monthly. A siege is of the county: each level of walls lengthens it, the besiegers must outnumber the garrison three to one, and the garrison wears down as the siege goes on.
- **Step 7's lean economy** (`crates/sim/src/economy.rs`), from the counties up:
  - **Tax and manpower:** each county a nation holds and controls pays tax and gives manpower by its people, raised by its own and its province's buildings (a city hall, a university, barracks).
  - **Production:** buildings earn by their county's people and cost upkeep. Producers make goods by the county's richness in their resource, raised by buildings that boost them (a mill).
  - **Goods:** coin is minted, trade goods sell at their value, and needs go into the nation's stock. Counties eat food from it, and spare needs sell at a quarter of their value.
  - **Subjects and regiments:** a subject pays a fifth of its tax to its overlord, and regiments cost their upkeep.
  - **Budgets:** the state keeps each nation's last month, which the AI and the UI read.
  - **Later:** markets arrive in M7. The numbers are in `data/content/rules.json` and `buildings.json`.

### Markets and trade

- **Goods** start from learn-cc's 42 resources, in three kinds:
  - needs that people and construction use up: food, timber, stone, iron;
  - coin, gold and silver, minted into the treasury;
  - trade goods: cotton, wool, silk, spices, wine, salt, furs, horses...
- **Trade between markets:** goods flow from where they're cheap to where they're dear, along land links between neighboring provinces and sea routes between port provinces. Each route has a transport cost, and each border a tariff.
- **Trade income** goes to the holders of the markets and routes it passes through.

### Pops and unrest

- **Pops:** each county's people are a few groups, each a culture, a religion and a size.
- **What pops do:**
  - grow with food and prosperity;
  - migrate toward better land and into colonies;
  - convert toward the state religion with effort;
  - assimilate toward the ruling culture over time;
  - pay taxes and fill armies.
- **Unrest** rises with foreign rule, a different religion, taxes, occupation and war exhaustion. Revolts raise rebel armies, and a county can break away.
- **New content:** each county's culture and religion in 1490, authored with checkers and reviewed by the user. The peoples of unowned land are already in learn-cc's content.
- **Later:** classes and needs.

### War

- **Armies** are stacks of regiments raised from the pops' manpower, led by generals, and paid each month. The regiment types are infantry, cavalry, and artillery once knowledge allows.
- **Movement:** armies march county to county over land links, in days, slower in rough terrain. A county can feed only so many men; beyond that, attrition.
- **Battles:** two hostile armies in one county fight over several days. The outcome comes from numbers, quality, terrain, leaders and morale, with a small random band.
- **Sieges:** a county's seat must be besieged before the county is occupied. Fortifications make that slower.
- **War score** comes from occupation, battles and the war's goal.
- **Peace** takes counties, makes subjects, takes money or releases nations, and is followed by a truce. Long wars bring war exhaustion.
- **Claims and reasons for war** (casus belli) decide what a war may take.
- **Units** (step 8, `data/content/units.json`): one roster for every nation, with local names, the user's call.
  - **The roster:** levy spearmen, pikemen, archers, handgunners, light cavalry, men-at-arms and bombards.
  - **Each has:** a cost, upkeep, training days, needs (iron), fire, shock, defence, siege power and speed.
  - **Local names:** janissaries, sipahis and akıncıs for the Ottomans, stradiots for Venice, francs-archers for France, and so on.
  - **Armies keep their mix:** regiments by unit. An army marches at its slowest unit's pace, so bombards slow it.
  - **Battles weigh the mix:**
    - each side's men deal harm by their fire and shock, and take it by their defence;
    - horse charges harder in the open and against foot without pikes;
    - the winner's horse cuts down more of the fleeing;
    - guns shorten sieges.
  - **Training replaces raising:** regiments are trained in a county over days, more at once in more populous ones. Men-at-arms need stables, and handgunners and bombards a foundry.
  - **Starting armies** (`data/content/armies.json`): estimates for the 46 playable nations, for the user to review; the rest raise what their manpower and tax allow, in their region's mix (European, steppe, Islamic, Indian, East Asian, South-east Asian, African, American). The AI trains toward its region's mix.
- **Step 5's lean version** (`crates/sim/src/military.rs`, `war.rs`):
  - armies of 1,000-man regiments, raised from manpower and money (trained by unit from step 8), with no generals yet;
  - marching over the counties' links (shared borders, and the straits in `data/map/adjacency-overrides.json`), longer into rough ground; an army may enter its realm's land, its allies', its enemies', the realms that grant it military access, and land no state holds (trespassing would be a cause of war). With an army selected, the land it can't enter is dimmed, and a refused march names the realm in its way or the sea (step 6);
  - battles lasting days until a side's morale breaks; the loser falls back to a neighboring county or is destroyed;
  - sieges of a month and more, longer for rough ground and capitals; attrition in enemy land and beyond what a county can feed;
  - the war score from occupation and battles; peace (counties, or making the other leader a subject) when the terms are worth no more than the score, moved by war exhaustion; then a five-year truce;
  - **reasons for war** (step 9, `crates/sim/src/claims.rs`):
    - a war is declared for a claim: a nation's 1490 land it has lost (its cores, for a hundred years), or a county bordering its realm it fabricates a claim to, for 100 ducats and a year (good for 25 years);
    - a war with no claim starts its attacker 15% weary of war;
    - claimed counties cost half in a peace;
    - the AI declares only for claims, fabricates them on its weaker neighbors' richest counties, and has a temperament from the seed;
    - an AI's peace with a player is offered to the player, who accepts or refuses it.

### Diplomacy

- Opinion between nations; alliances that are called into wars; truces.
- **Subjects:** vassals and tributaries, which can be annexed over time.
- **Aggressive expansion** angers the neighbors of the land taken, and anger raises coalitions. This is the brake on snowballing toward world domination.
- Personal unions come with rulers, after v1.
- **Anger and coalitions** (step 9): each county taken in a peace angers the realms within two links of it, twice as much without a claim, and anger fades by 3% a month. A realm angry enough (100%) joins the defenders of any war the conqueror declares. This is the lean form of aggressive expansion.
- **Military access:** a realm may let another's armies cross its land. It is asked for and granted at once unless the asker is at war with one of its allies. Either side may end it, and war between them ends it; armies left where they may no longer stand go home. The AI asks when the way to its enemy is closed (step 6).
- **Step 5's lean version:** alliances between nations that answer to no one, made when a third, stronger realm borders them both; the defender's allies join its wars; a subject fights in its overlord's wars and makes no war or alliance of its own. Opinion, aggressive expansion, coalitions and annexing subjects come with diplomacy in v1.

### Seas and discovery

The starting point is 1490 as it was: Portugal is working down Africa's coast in ships that could cross the Atlantic, the Indian Ocean already trades from Africa to Malacca, and Ming China has stopped sailing far. What happens next is played, not scripted.

- **Seas:** learn-cc's sea zones and coastal waters, ported with the map pipeline. Each coastal province owns the waters within 50 km of its coast.
- **Fleets:**
  - galleys, cogs, carracks and caravels to begin with, and more as knowledge grows;
  - how far a ship can sail on open sea depends on its type and on the nation's navigation;
  - fleets carry armies and fight battles resolved like those on land;
  - ports and coasts can be blockaded.
- **Map knowledge per nation:**
  - the counties and sea zones a nation knows, set for 1490 by sphere: Christendom, the Islamic world, the Indian Ocean, East Asia, Mesoamerica, the Andes...;
  - widened by exploring fleets and armies, by contact and by trade.
- **Colonies:**
  - a nation settles an unowned county it can reach by land or sea;
  - the natives stay and may resist, trade or mix;
  - a colony grows into a full county.

### Knowledge and infrastructure

The user's model: every nation starts with the knowledge and infrastructure it really had in 1490, such as Portugal's navigation, the Ottomans' artillery, or Ming China's manufacturing and administration. Any nation can develop in any area, and the player's choices set the direction: an Asian port can become an industrial hub before any in Europe.

- **Knowledge is a graph of fields**, shaped like modern disciplines. Each nation has its own level in each field it knows.
- **The fields of 1490:** navigation, shipbuilding, metallurgy, fortification, agriculture, administration, commerce and manufacturing. Astronomy, mathematics and medicine join them (proposed), since they were sciences already: Portugal's pilots steered by astronomers' tables.
- **New fields emerge** from their parents as those grow. For example:
  - engineering from fortification, manufacturing and mathematics;
  - chemistry from metallurgy and medicine;
  - statistics from administration and mathematics;
  - life sciences from medicine and agriculture;
  - physics from astronomy and mathematics, then electricity from physics and chemistry;
  - computer science from mathematics, statistics and electricity.

  The first nation to meet a field's conditions founds it. Others learn it through contact and trade, or found it themselves. The graph is authored when the system is built.
- **It grows** by investment (patronage, schools, academies) and by practice: building ships raises shipbuilding, and wars raise the military fields.
- **Infrastructure** is the buildings in each county and province.
- **Advances unlock** when a field reaches its level and the infrastructure is there. Ships that cross oceans need a shipyard; bastion forts need fortification; factories need a manufactory first.
- **v1 is lean:** the fields of 1490 with their endowments, investment and practice, and the advances the v1 systems need. The fields that emerge later, and the eras beyond the age of sail, come version by version.

### After v1

- **Rulers and heirs:**
  - a ruler has a few skills, an heir and a dynasty;
  - successions, regencies and royal marriages;
  - personal unions, such as Poland–Lithuania, already joined in 1490;
  - admirals lead fleets beside the generals.
- **Movements and events:**
  - big currents arise from conditions in plausible places rather than on fixed dates: a reformation where the church is rich and the printing press has spread, a new dynasty where a realm is weak;
  - historical events add flavor and choices when their conditions hold.

## Art direction

- **Map modes** (the user's call, 29 October; flat maps and no portolan mode since 6 November): the map is one of several modes, each holding from the world view to the closest zoom, chosen at the bottom right or with the keys 1, 2 and 3. Every mode but the terrain is a plain flat map, light to draw. Economy, religion, diplomacy and military modes come with their systems.
  - **Terrain** (the default): the land as it lies, after the reference pictures. Each realm's border is a solid band on the ground in its holder's color as the political map shows it, on each side; a subject's side carries two bands, its overlord's color outside its own (only its own where it meets its overlord).
  - **Political**: a flat map on the portolan chart's vellum, the map's own color (unheld land keeps it bare); each county's holder's color is washed over it, pale, like ink on paper (the user's call, 7 November); subjects paler still, banded in their overlord's color; a flat sea, lighter over the shelf. Neighbors' colors are kept apart as shown (`scripts/content/colors.ts`: the largest nations keep theirs, smaller ones move the least they can). What's picked shows by its wash: the selected nation stronger and the world fainter, the selected province in full, the hovered one stronger.
  - **Resources**: a flat map, each county in its chief good's color, with the terrain's border bands.
  - **The flat maps' look** (the user's call, 7 November: "too simple"): flat from afar, like a printed atlas closer in. The land rises from the sea: its edge is lit on the side toward the sun and shaded away from it, and it casts a soft shadow on the water; a light, narrow earthy rim goes on under the water as a sandy shallow fading into clear coastal water (no dark coast line; the user found a stronger rim muddy). From mid zoom a soft relief from the terrain's heights comes in, up close a paper's grain and three faint water lines along the coast, as engravers drew them. Lakes stay clear.
  - **The portolan chart** (Vesconte, Dulcert, the Catalan Atlas, Benincasa: aged vellum, rhumb-line networks in the eight winds, half winds and quarter winds, a painted rose, a scale of leagues) is no longer a mode: it is to be the fog of war, faded over the land and sea a nation doesn't know (step 14).
- **Borders drawn on the ground** (the user's calls, 10 to 13 November: "like they are drawn onto the soil, not like lines on a 2D digital map"; then "they shouldn't look transparent ... solid colors, the exact same color with the country color in political map", "not like real ink", "much larger on the closest zoom, but ... they should get smaller with the exact same ratio with the earth"; then, of the bands, "what are those cuts and weird shapes", "thicker at some places and thinner on other", and "the overlord border is for the outer border of the whole country, the subject border is to show this region is autonomous"):
  - **Lines** (`map/line.gdshader`) are a few screen pixels wide at any zoom: plain strips, each pixel one coat (the stencil).
  - **Bands** (`map/band.gdshader`, `crates/mapmesh/src/bands.rs`) are the land within some distance of a border, on each side of it, in its holder's political color (washed over the vellum, a subject's paler), solid, with a rim of the holder's full color along the border (EU5's look, the user's reference), on the land only (the coast field cuts them at the water). Their width is in map pixels, so they shrink with the land as the camera draws back, never under 2 screen pixels.
  - **Who gets which band:** a realm's outer border (the other side answers to another head, or to no one) carries the realm's band in the head's color, 0.7 map pixels (some 3.5 km), and where the land there is a subject's, the subject's own band inside it, half as wide. A border inside a realm (a subject with its overlord, or two subjects of one) carries only a subject's own band, half as wide, on the subject's side; nothing on the overlord's own land. On the flat political map the land itself is colored: only a subject's land along the realm's outer border gets a band, in the head's color, fading inward.
  - **No cuts, folds or spikes, at any width:** the geometry is a trapezoid on each side of every stretch of border, a fan around the outside of each corner, and a fan across each county's corner where borders meet. These overlap freely; every vertex knows how far it is from the border, and the shader keeps for each pixel the piece nearest its border (it writes the depth from that distance alone, a realm's band always in front of a subject's own; those depths are nearer than anything on the map, so the ground can't cut a band where it rises between the band's vertices, and houses and soldiers mark their pixels in the stencil so the bands keep off them). So the band is exactly the ground within its width of the border, however the border winds, and its rim is as wide everywhere. A side with no band is still drawn, unseen, to keep its land from the other side's pieces (inside a sharp turn, across a narrow neck).
  - **Smoothed borders** (`smooth_borders`): the borders between counties are relaxed six times, through their junctions along the straightest pair of borders, coasts and junctions on them kept. Each point is pulled from no further than 0.6 map pixels along its border: a border ruled straight across the land has its next point many pixels off, and pulled from there a junction ran far along it, dragging the borders that meet there into a spike (the "heavy spikes" by Brescia).
  - **No slivers in the land** (`splitPinches` in `scripts/map/subregions.ts`): districts and admin-1 units were drawn apart, and where their lines disagree a county ran a hair's breadth into its neighbors. A county's polygon is cut wherever two stretches of its borders come within 1.2 km of each other across its inside; what hangs on by such a pinch, thinner than 2.5 km and touching nothing else of its county (a spike's end), is a stray piece like any other and goes to the neighbor it borders most. Lobes behind a narrow waist, bridges between lobes and coasts are left alone.
- **What's picked is lit on the land, not outlined** (the same call: no white line around a province): the political map by its wash; the terrain and resources maps lighten the hovered province a little, the selected one more and its picked county most, and dim the rest of the world a little when a nation is selected (blended between the county image's pixels on the terrain, so its edge is soft).
- **Rivers** (`crates/mapmesh/src/rivers.rs`, `map/river.gdshader`): water as the map's own water is, not paint on the ground (13 November: "rivers are water, too"): on the terrain the terrain's water by the shore (its shallows down the middle, deeper for a wide river, lighter toward the banks, its waves, foam at the banks) with a sandy bank as a low coast has; on the flat maps the flat sea's coastal water with the coasts' brown line, as the lakes there. About as wide as rivers truly are (0.1 map pixels and 0.12 more per unit of Natural Earth's weight: a great river some 1.7 km, a brook some 650 m), never under three screen pixels; how soon one shows still goes by its weight. Natural Earth's stretches that run one into the next are one course, relaxed (its zigzags drawn for a smaller scale smoothed out), drawn on the borders it runs along (13 November: rivers and the borders that follow them "cross each other constantly": a run of at least 1.5 map pixels within 0.8 of a county border running the same way is put on that border, walking it one way and on to the next border only where they meet; the rivers are drawn over the lines, so the river hides the border's line and its bands show on either bank), smoothed into curves, its steps back (turns sharper than about 107°, from the source's points) taken out, its width easing from one stretch's to the next. Each course meanders: its line swings from side to side in the shader, bends some fifteen of its widths apart, each its own, in trains with nearly straight reaches between; the phase and the swing come per vertex from the mesh, the swing at most 0.4 map pixels (a great river's course is in its points already), calmed to nothing where rivers meet, along a border, and within half a tight bend's radius, and straightened by the sea. At a bend, no vertex is pushed further inward than the bend's radius, so the strip never folds (it did, and meanders swung into the fold drew spikes). On that, each course wanders a little and each bank is uneven (noise along its length). A spring thins to nothing and fades into the ground. A tributary is drawn on to the river it joins (an end within half a pixel of another river joins it).
  - **A river and its water are one water** (13 November, twice: "the river and the sea should look like they are one piece at the mouth"; "Just merge the river with the lake! ... don't draw a boundary between them ... they are both WATER"): a river's color is the map's own water as it is by a shore, by the distance to the land (here, its banks), with the same depth, waves, foam and, on the flat maps, the same earth going under and the land's shadow; so at a mouth river and lake are the same color. A mouth is known as one (`MOUTH` in the mesh, with which way its water lies): the river opens toward it over its last six widths (to twice its width) and runs on 1.2 map pixels past it into the water, turning toward it and opening four times wider, with no banks there, over the shore the map draws across the mouth, and fades out where the water around is the same. Its banks so run on into the shores either side.
  - **The lakes are those of the start date:** dam reservoirs are left out, those Natural Earth files as reservoirs and, as it also files many as lakes (unnamed, or under another source's name), any whose name says so and those `data/map/lakes.json` lists by a point in each (the Euphrates' at Birecik, the Dnieper's at Kaniv, 38 in all), so their rivers run where they ran.
  - **Rivers meet the water as the map draws it** (`crates/mapmesh/src/water.rs`; 13 November: rivers that cross a lake and end a few pixels later, that pass a lake by, tips around the lakes): Natural Earth cut them to its own lakes and coasts at full detail, and the map's lakes are smaller and lie a little elsewhere. A river is cut where it enters the water drawn. By a lake (water its shores go all around), it's also cut where it comes within half a pixel of the shore, and drawn on to the shore there: a river that passes a lake by runs into it and out of it again. The stray pieces left go: a tail between a lake and a free end shorter than 3 map pixels, a piece from one shore of a water to another of the same shorter than 5 (a lake's centerline across a spit the map draws as land, a river along a coast in and out of the sea); a piece between two waters stays (the Rhine between the Untersee and the Obersee). A free end within 1.5 map pixels of a shore, not behind it, is drawn on to it, and one with a lake ahead within 3.5 (a long narrow lake is shorter on the map than it is).
  - **No rods** (13 November: "like they are some rods on the ground"): Natural Earth's line is coarse in places (the Yangtze below Yueyang has stretches of seven map pixels between two points), and such a river ran as straight as a ruler. A stretch longer than 1.2 map pixels between two points is given bends (`bent`: points every half pixel, swung up to 0.8 to either side, none at its ends, the same every time). And a river is no longer drawn on a border ruled straight across the land (a stretch of border over 2 map pixels with no point between).
- **One coast in every mode:** the terrain's shore is where the coast field crosses 0, and the counties' shapes are cut to that line (`scripts/map/conform.ts`), so borders, fills and the shore agree at the closest zoom.
- **The terrain up close:**
  - gently raised ground (14 November, on trial; the ground was flat for a day, after the user's "the landforms, especially the mountains, affect our visuals so much, I'm sick of seeing skewed things everywhere": borders, bands, rivers, lakes and towns, laid on raw heights that rose twelve times life size under a tilted camera, were pulled out of shape wherever it was steep). Other games' maps look raised and nothing on them is skewed because they raise a smoothed, tidied surface a little and keep the water level; so does this one now. What is raised is the relief (`relief.i16.zst`): the heights smoothed over some 12 km, high ground pressed down (a height h stands as 3,000 x (1 - exp(-h / 3,000)) m: hills show beside the Alps, the Alps beside Tibet), and level along every shore (the land within two map pixels of a sea or lake lies at the water's level and rises from there over six more), at `RELIEF_SCALE` world units a metre. The fine heights only shade it, so the mountains' faces, rock and snow are as they were on the flat ground. If it reads as skewed anywhere, `RELIEF_SCALE` 0 is the flat ground again;
  - the land's colors from space (NASA's Blue Marble), graded toward the pictures' palette: warmer, darker, greens less saturated;
  - forests as a continuous canopy with ragged edges and clearings, groves from mid zoom and crowns up close, casting shade;
  - fields as a patchwork of strips with hedges, rock and erosion gullies on steep slopes, snow lingering in gullies and on faces away from the sun, beaches along low coasts;
  - rivers that widen downstream; water by depth with waves and foam; haze when the camera tilts;
  - each pattern fades into its average once it's finer than a few screen pixels;
  - **Settlements as models** (step 7, one per county since step 11, `map/settlements.gd`):
    - each county's seat is a cluster of houses put together from Quaternius's Medieval Village MegaKit (CC0) by `tools/build_houses.gd`;
    - more and bigger houses the more people the county has, set on its own land;
    - walled counties are ringed by walls and towers, with a keep at the middle of the great ones;
    - houses are drawn about four hundred times life size, as the reference pictures draw towns, and only up close;
    - roofs are tinted by region.
  - **A port city as one piece** (15 November, on trial at Genoa: `CITY` in `map/settlements.gd`). The first trial (14 November: towns of many small houses on lots) the user refused: "a bunch of orange roofs and some cheesy shapes ... don't think a city as a bunch of the same simple building scattered around"; they asked for one good-looking big coastal city first. So a city is designed, after the bird's-eye city views of the age (the view of Genoa in 1481, Braun and Hogenberg), and drawn as one mesh (`crates/mapmesh/src/city.rs`). The user's notes on the first one (15 November: "much better now, but it can be much much better") shaped the second: real surfaces in place of flat color ("drawn on microsoft paint"), no gray ground ("fresh cement"; "modern cement was used first in the 19th century"), walls "imposing and splendid", more kinds of buildings, an irregular boundary, fields that are "continuous land pieces with their borders between them" and not "rectangle stickers on the forest", villages a way off, and no army figures until their step.
    - It keeps to its own county: it lies along as much of the shore as is its county's, where the county leaves it the most room inland (not far from the seat), and no deeper than the county goes. Laid out in its own coordinates, along the smoothed shore and inland from it, so its streets run with the shore and up from it and it bends with its bay. Its outline is its own: uneven, blunt at one end and thin at the other, with a quarter that bulges out. Nothing on water, another county's land or steep ground.
    - Its great buildings each have a precinct that the blocks make way for, placed where each belongs if it fits there: the cathedral in the middle (a cross of striped marble under a dome, its bell tower, its baptistery), the palace on the harbor (four wings around a court over an arcade, a tall tower), the citadel on the highest ground at the town's back (its own curtain and round towers, a keep; greater from 200,000 people), the market (a brick-paved square, a loggia, stalls, a fountain), a domed brick church, friaries around their cloisters (more of each in a bigger town), with monuments on the squares; parish churches and nobles' palaces and towers stand among the houses, and the arsenal's sheds on the waterfront.
    - Its fabric is rows of blocks between streets, each block houses wall to wall around a courtyard (or back to back), every house with its own frontage, height, plaster and roof, taller toward the harbor and the middle; the row on the harbor stands over an arcade; the last rows are as shallow as the outline leaves them, and trees fill what room is left inside the walls.
    - The harbor: a stone quay along the true shore, piers, a mole around the roadstead with a light at its head, a great lighthouse on the far point, carracks at anchor, galleys at the piers, boats by the quay.
    - Walls from water to water: straight stretches of a thick curtain (its walk behind battlements, on a plinth) from great tower to great tower, turning at each; the towers' crowns stand out over their shafts, some under roofs; a gatehouse over a dark archway between two towers where each street leaves; the line goes out around the citadel.
    - The country: the land around is cut into fields of every shape (the cells around scattered points, bent a little), each against its neighbors with a hedge along the edge: sown, fallow, meadow, vines; all farmed by the walls and around the villages, less and less away from them, fading into the wild. Villages a way off, each a street of houses (thatch among the tiles) with its church, on level ground; a road from each gate to a village, houses along it by the gate and cypresses farther out; windmills on the rises.
    - Surfaces are photographs of the real stuff (plaster, masonry, roof tiles, planks, brick, cobbles, earth, grass, brick paving: CC0, from ambientCG, `data/city/sources.json`; `npm run city:download` and `npm run city:build` write `godot/map/art/city/`, committed, with their credits), evened to middle gray so that a face's own color tints them, each with its normals. `map/city.gdshader` gives each face its surface, lets the sun catch its grain (warm sun, the sky's blue in the shade), and draws its pattern: windows by bay and storey with their surrounds, glass or shutters, doors at the street or an arcade's arches, tall windows on marble and brick, merlons cut from the battlements. `map/city_shadow.gdshader` lays every building's shadow on the ground and the water (the same mesh carried down the sun's rays, one coat a pixel through the stencil). `map/city_ground.gdshader` lays the ground in the order it is drawn (fields, the town's own earth from the water to a little past its walls, cobbles around every block, paved squares, courtyards, roads), each kind with its surface, the fields with their furrows or rows and their hedges, the farmed land's edges fading out.
    - It is drawn 1.3 times its layout's size (`CITY_SCALE` in the bridge: at 1.7 Genoa's small county had no room for both its landmarks and its houses), and the camera comes down to 12 map pixels (from 25) to see it.
    - Army figures are off (`SHOWN` in `map/army_figures.gd`) until the armies' own step gives them figures in scale with the towns: an army is its banner alone.
    - To come once the look is agreed: inland towns and smaller places in the same manner, each culture's own buildings (the user's idea: nomads' tents, say), the whole world.
- **Borders** stay crisp vector lines at every zoom.
- **Reference pictures** (the user's, 28 October), in `docs/art/` on the server. They're other games' screenshots, so they stay out of git:
  - Europa Universalis V: Japan (`eu5-japan-1337.jpg`), Rome and Lazio flat and tilted (`eu5-rome-1517*.jpg`), Cairo and the Nile delta (`eu5-cairo-1337.jpg`), Poland at war (`eu5-poland-1337-war.png`);
  - Total War: Attila: Ravenna and the Adriatic (`attila-ravenna.jpg`), Britain from above (`attila-britain.jpg`); Empire: Total War's campaign map (`empire-total-war.jpg`).
- **What the pictures share,** and the look takes:
  - **Painted terrain with real relief:** shaded mountains, forests as many small trees, fields and dry plains, rivers that widen toward the sea, beaches and cliffs, water lighter in the shallows and dark in the deep.
  - **Life up close:** towns as clusters of roofs that grow with the town, roads between them, ships under sail, smoke.
  - **Names painted on the land** in large ink serif letters that bend to fit the region: a realm's name across the realm, smaller names for provinces and counties.
  - **Thin borders** in the realm's color, occupied land hatched in the occupier's color, the selection outlined in a bright line.
  - **Atmosphere:** clouds and storms over the sea, haze toward the horizon when the camera tilts. Up close, land a nation doesn't know lies under cloud, as in Attila (proposed); from afar it is blank parchment.
  - **Markers:** a place's name on a small plate with its holder's flag; an army as a flag with its strength and a bar; a siege as a ring that fills.
- **Cost:** these looks are heavy for the Iris Xe and the Adreno 740. Each piece is measured on the laptop and the phone as it's built; what doesn't fit in 60 fps becomes a graphics setting.
- **UI** (redone in step 12 at the user's word, "hand-crafted, royal, the spirit of discovery and conquest"):
  - **The look:** panels are sheets of vellum in gilded frames (`ui/sheet.gd`): the parchment carries faint portolan rhumb lines in black, green and red from the wind rose of Aguiar's chart of 1492 (`ui/parchment.gdshader`), and they're written in dark ink with red rubrics as the charts and books of the age were. Titles are Cinzel on tooled leather bands; text is EB Garamond; the date is in IM Fell. The art (vellum, frames with corner ornaments, leather, gilt medallions and tiles, the astrolabe, the painting) is drawn by `npm run ui:build` from free sources, gold shaded there as relief from height fields; game-icons symbols on medallions are gilt in relief (`ui/gilt.gdshader`), on vellum in ink.
  - **Everything clickable is a symbol:** a gilt medallion (tabs, orders, the clock's speed) or tile (building slots, regiments, goods), named on hover, and on a phone by a long press; an order that can't be given greys with the sim's reason. Text buttons are only in the menus. Every tooltip, a control's or the map's, is a slip of vellum drawn by `ui/tips.gd`: Godot's own tooltips are off (project.godot), since each is a window hung on its control, and clicking a control while its tooltip showed logged "Attempt to disconnect a nonexistent connection" errors in the exported game.
  - **No top bar.** The top left corner holds the realm's banner in a gilded frame (144 by 104), stirring in the wind, with a badge while at war; it opens the realm's pane, whose tabs run down beneath it: overview (a card per area, each opening its tab), government (form, title, house, standing, capital, subjects), economy (the treasury and the month's ledger as bars), military (men, manpower, weariness, each army as a card), production (the realm's goods and buildings as tiles), diplomacy, and faith and culture.
  - **The side pane,** at the right edge between the clock and the map modes, shows what's picked on the map with tabs across its top: a province (its counties as cards with their slots; the picked county's buildings; its walls, levies, sieges and claims), another nation (the realm's tabs, the player's dealings with it under diplomacy), an army, or a war (its score and sides; the peace for the side's leader).
  - **The time:** one small instrument in the top right corner (`ui/clock.gd`): an astrolabe after Chaucer's plate, a little larger than the map modes' medallion, its rete and alidade turning with the year; a click pauses or plays. Small gilt pushers at its sides slow and quicken time, gems around the foot of its rim show the speed from the slowest on the left (a click on one sets it), and the date is on a banderole hung beneath it.
  - **The map's modes** fold out of a medallion in the bottom right corner; the game menu's medallion (the cog) is in the bottom left. The news comes as slips at the foot of the screen; frame times show with F3.
  - **The menus** (`ui/menu.gd`): the game opens on Uccello's Battle of San Romano (also the boot splash) behind a column of vellum: Continue, New Game (pick a realm from the list or its land on the map, see its card, begin as it or watch), Load, Settings (full screen, the default; the interface's scale; vsync: `ui/settings.gd`), Credits, Quit. Escape or the cog opens the game menu: resume, save, load, settings, back to the opening screen. Saves (`ui/saves.gd`) are the sim's in user://saves/, with an autosave each New Year's Day, three kept.
  - **Content behind the panes:** each nation's government (form and title), ruling house, religion and culture of 1490 (`religions.json`, `cultures.json`), shown only for now; `SimHost.realm(n)` gathers a realm's goods and buildings.
  - touch layouts come after v1, and Android keeps building as a check.

## Architecture

- **The sim** (`crates/sim`) is a Rust library with no Godot in it, ported from learn-cc's design:
  - **Content and state are separate.** Content (the world of 1490 and the rules) is compiled at build time into a compact file the sim loads, never validated at start-up. State is what changes, and with the day's pending orders it is the save.
  - **State holds integers only:** money in hundredths, shares in basis points; content holds no floats either (coordinates in millionths of a degree). Ids are dense indices into vectors, each kind sorted by its string id in content, so the same content always numbers things the same way; collections are walked in id order, never in hash order.
  - **Orders are commands.** Each has a `validate` and an `apply` and is queued as (day, issuer, sequence). The UI calls the same `validate` to grey out a button and show the reason, checked against the day's state with the issuer's earlier orders applied.
  - **A day's step** applies that day's commands, then the systems in a fixed order, each on its own cadence (daily, monthly, yearly).
  - **Randomness** comes from streams seeded by (seed, tag, keys), so the systems don't disturb each other's draws.
  - **Saves and replays:** a save is a header (kind, format, the content's hash) and the state with the day's pending orders; a replay is the seed plus the command log. A save loads only with the content it was made with; both reload to the same state hash. Migrating saves across content changes comes with the first release.
  - **The AI** (`crates/sim/src/ai.rs`) runs on the sim thread outside `step`, each nation every fifth day. It keeps no memory: it reads the same state a player has (terra incognita included, once it exists) and gives orders through the same queue, so a game with AI nations saves and replays like any other, and the same seed plays the same game. Step 5's AI keeps the regiments its tax pays for, declares war on weaker neighbors now and then, seeks allies against a stronger one, sends each army on an enemy army it can beat or the nearest enemy county, and makes peace when the score allows or when it's losing.
- **The bridge** (`crates/bridge`) runs a session on its own thread (`runner.rs`). GDScript starts or loads a game from the content file's bytes, submits and validates orders, and polls what each day changed; speed and pause are settings of the session, not commands. Whenever a day changes who holds what, the sim thread sends a snapshot of it (`Politics`: each county's holder, province and occupier, the provinces, each nation's overlord, the wars and alliances), and every day where the armies stand, the sieges, the treasuries and the war scores (`Field`); the UI reads them between days (`nation`, `province`, `county`, `army`, `war`); a province's panel asks the sim for its counties' buildings, options and training at once (`county_views`). Rarer questions (what a peace is worth) are asked on the sim thread between days. The player's nation is a setting of the session too: the AI plays every other. Counties, nations and provinces are numbered from 1 there, as the map numbers them.
- **Godot** draws, takes input and shows the UI; no game rule lives there. Everything lies on the map's own grid (one world unit a pixel of the county image; x east and wrapping, z south). The map's mode is a global shader parameter (`map/map_mode.gdshaderinc`) every map shader reads; `main.gd` hands it to the layers:
  - **Borders and rivers** (`map/world_map.gd`): learn-cc's vector shapes, the borders built into lines at load (`crates/mapmesh`) that know which county lies on each side, styled on the GPU from small textures (each county's holder and province, each holder's color, overlord and realm, and what's selected), so a conquest rewrites a few bytes. Their bands are a fixed number of screen pixels wide: the terrain and resources modes' holder bands, the political mode's subject bands, and the selection in gold. In the flat modes the counties' shapes are filled (`map/fill.gdshader`) over a flat sea (`map/sea.gdshader`), and the terrain isn't drawn. Rivers (`map/river.gdshader`) are strips from Natural Earth's rivers of 1000 AD, as wide as their stroke weight.
  - **The terrain** (`map/terrain.gd`): chunks of one grid mesh, finer near the camera, raised by the relief (`relief_map` in `terrain.gdshaderinc`, at `RELIEF_SCALE` in `main.gd`) and shaded by the heights (`height_map`). The shader paints the land from Blue Marble, land cover and a snowline by latitude, with patterns from a tiling noise texture the bridge makes (`crates/mapmesh/src/noise.rs`); water by depth, with the shore where the coast field crosses 0. Borders, bands, rivers, names, houses and soldiers stand on the same relief (each shader reads it through `ground_height`); occupied land is striped from the county image. The ground never hides what is drawn on it (lines, rivers and names are drawn without the depth test; the bands write depths of their own): it is too gentle to stand in front of anything, and the drawn pieces and the terrain's chunks don't share vertices. The camera finds the ground it sees by casting rays against the same relief in Rust (`Heights`, with cells of two map pixels).
  - **The camera** (`map/map_camera.gd`) looks at a point of the map from a height above the ground there, straight down from far up and tilted up close. The player turns it around that point and tilts it (the user's call, 14 November: "so we can feel the 3D better"): with the mouse, a drag with the right button (sideways turns, up and down tilts; a right click still marches or steps back, on release); on a phone, two fingers twisting turn it (after ten degrees, so a pinch doesn't) and two fingers dragged up or down together tilt it. Home brings back north and the first tilt, and a view left within eight degrees of north settles on it. The tilt stops at 35° below the horizon: the ground hides nothing drawn on it, which only holds while the view is steeper than the slopes. Names lie on the map and turn with it.
  - **Names** (`map/names.gd`): realms', provinces' and counties' names along curves fitted to each one's largest stretch of land (`crates/mapmesh/src/labels.rs`), as glyph quads of MSDF fonts (Cinzel, EB Garamond), each kind over a band of camera heights. After conquests, curves are placed again on a thread of the bridge's and glyphs laid out a few milliseconds a frame.
  - Picking uses the county-id image, after the camera's ray meets the terrain.
  - **The resources mode** (key 3): each county's land in its chief good's color, and that resource's game-icons.net symbol at its seat (CC BY 3.0, credited in `godot/ui/icons/LICENSE.md`; written by `npm run content:icons`).
  - **Soldiers on the map** (step 8, `map/army_figures.gd`): up close, each army is a small group of figures built from boxes in its nation's color: a standard-bearer, and foot, horse and guns in its mix's shares. They bob as they march.
  - **Armies** (`ui/army_markers.gd`): a banner per army over its county on the ground, in its nation's color with its men and morale, moving along its way to the next county; crossed swords for a battle, a bar for a siege, the picked army's path ahead of it. Occupied land is striped in its occupier's color (terrain.gdshader).
  - Selection goes country first: a click picks the nation holding the county (lit with its subjects), a second click on its land picks the province, lit on the land with its counties' borders drawn clearly and the clicked county lit more, and its panel lists its counties with that one unfolded and its Build and Train menus; a click on a banner picks the army, and a right-click marches the player's army there (on a touch screen, a tap marches it, and Android's back steps back). The side panel, top bar, news and tooltip (`ui/`) show what the bridge reports, and each order's button is greyed with the sim's reason when it can't be given.
- **The content pipeline:**
  - learn-cc's `scripts/map/` and `scripts/terrain/` (TypeScript, with their tests) build the map and the terrain into `build/`, and `scripts/map/export.ts` writes what Godot draws into `godot/data/map/`: shapes, the county image and a coast field (each pixel's signed distance to the shore). It cuts the counties to the field's outline first, so the shapes, the image and the field share one coast. Ported in step 3, they rebuilt learn-cc's map byte for byte.
  - Counties come first, then provinces are made of them, so the two always agree. A piece of a county cut off inside its neighbors' land (cutting units between seed points leaves thousands) goes to the county it borders most (step 10, `dropStrays` in `subregions.ts`). The map build reads the content for this: a piece with a county's seat, harbor or landmark on it (within 3 km) stays, and a piece of 1,000 km² or more moves only if enclosed and only within its province's holder's realm. So content edits to seats, harbors, landmarks or holders call for `map:build` again, like map edits.
  - `scripts/map/export.ts` also writes the rivers (`rivers.bin.zst`) from the built map's rivers of 1000 AD, and the counties' links for the sim (`data/content/links.json`): shared borders and straits, with the distance between their middles.
  - `scripts/terrain/export.ts` resamples the raw rasters onto the map's grid into `godot/data/terrain/` (20 MB): heights in metres, eased at the shore so the land meets the water where the map's coast is; the relief the ground is raised by, at half the map's size (those heights smoothed, pressed down where high, level along the shores); the sea's depth; the land's colors from NASA's Blue Marble Next Generation (July 2004, public domain), without today's water; land cover at full size (trees, conifers, crops, bare land; Copernicus LC100, CC BY 4.0); each lake's surface.
  - `crates/content` compiles `data/content/` into `godot/data/content.bin`. Its serde types are the content's format, and its checks are learn-cc's; `scripts/content/` checks the content against the map.
  - No build depends on learn-cc.
- **Performance targets:**
  - 60 fps on the laptop (Iris Xe) and on the S23 Ultra;
  - the top speed holds with every nation's AI running;
  - a batch of changes never stutters the map.
- **Checks before every commit** (`scripts/check.sh`):
  - rustfmt, clippy with warnings as errors, and `cargo test`, including the golden hash, saves and replays, the content file being up to date, and the map numbering counties as the sim does;
  - the pipeline's types and tests, including the content against the map;
  - the Godot bench (`-- --bench`) on the GPU, and the Linux and Android exports.
