# Action plan

Agreed with the user on 27 October 2026. Each step ends green and committed.

## Step 0: Setup

- The repo, this plan and a CLAUDE.md.
- Tools on the server: Godot 4.7.2, Rust with the Android targets, Android's command-line tools and NDK, a JDK and xvfb (`sudo apt install openjdk-17-jdk xvfb`, run by the user).
- The same Godot on the user's laptop; the project reaches it through git.

## Step 1: The trial (go or no-go for Godot and Rust)

1. learn-cc's pipeline exports the 4,534 counties of 1483 as a county-id image on a rectangular map that wraps east–west, with a table of counties, holders and colors.
2. Godot draws it: holders' colors through a palette, borders drawn by the shader, stateless land pale grey, 60 fps panning and zooming on the laptop.
3. A Rust stub on its own thread ticks days and hands over 500 conquests at once; the map recolors without a stutter.
4. A Linux build runs on the laptop and an Android build on a phone or an emulator here.
5. Screenshots taken on the server's GPU.

If only Rust on Android fails, the stub is retried in C++; if Godot itself disappoints, we decide again (Unity next).

Result (27 October): every item works. The county-id image looked blocky on the laptop (lakes became hexagons) and left dark triangles where three counties meet, so the map is now drawn from learn-cc's vector shapes: four detail levels triangulated in Rust at load (`crates/mapmesh`), and borders as lines a fixed number of screen pixels wide whose style the shader takes from the county-to-holder table, so a conquest still only rewrites that table. The id image stays for picking. On the server a frame takes 2.2 ms and a batch of 500 applies in 0.05 ms. The laptop (Iris Xe) holds 60 fps with the GPU at about 4.5 ms, with an occasional frame of 30 ms or more; the S23 Ultra (Adreno 740) holds 60 fps with no slow frames and the GPU at 7.5 ms, and looks the same as the laptop. The emulator runs it too (SwiftShader Vulkan; frame pacing off there, since it hangs the emulator); pinch needs `disable_scroll_deadzone`.

## Step 2: The design (plan mode, with the user)

The core loop (what a year of play is), the first version's scope, art direction (from pictures the user likes), the UI for desktop and tablet, the start date. Output: `docs/design.md` and a roadmap.

Done on 28 October: `docs/design.md`, and the roadmap below from step 3 on.

## Step 3: Foundation

The repo's skeleton (the Godot project; a Rust sim crate with no Godot in it and a bridge crate; learn-cc's pipeline ported), the deterministic core in Rust (randomness, fixed-point, hashing, the calendar, saves) with golden tests, and automatic checks.

Result (28 October):
- **The pipeline:** learn-cc's map, terrain and content pipeline and its data now live here. They rebuild learn-cc's terrain tiles and map byte for byte, and Godot's map data unchanged.
- **Content** is compiled by `crates/content` into `godot/data/content.bin` (1.2 MB). Its serde types are the format, with learn-cc's checks; the TypeScript side checks it against the map. Content now says towns (learn-cc's sites) and holder (owner).
- **The sim** has its deterministic core:
  - seeded random streams, fixed point, hashing and the calendar;
  - content and state kept apart;
  - commands with `validate` and `apply` (provinces drawn by their holder, and a debug conquest until war exists);
  - the day's step with systems on cadences;
  - sessions, saves and replays.
- **Tests:**
  - a golden hash;
  - saves that reload and replays that play back to the same hash, on a tiny world and on a year of the real one with 6,000 conquests (0.06 s);
  - the content file up to date, and the map numbering counties as the sim does.
- **The bridge** runs a session on its thread; Godot starts the game from the content file and sends the conquest button as an order. The bench is unchanged: 2.2 ms a frame on the server, and a batch of 500 applies in 0.05 ms.
- **Checks:** `scripts/check.sh` runs every check in about 35 s. The Android build runs on the emulator, conquests included.

## Step 4: The world of 1483 in Godot

The political map at learn-cc's level (country-first selection, subject bands, names on the land, tooltips, the side panel); from afar the portolan chart, up close the terrain of the reference pictures with real heights and painted ground (land colors baked from the vector shapes into a texture, borders following the heights), the camera with tilt; desktop and Android builds.

Result (28 October):
- **The terrain's data:** `npm run terrain:export` puts heights, depth, painted ground and land cover on the map's grid (13 MB), and the map export adds a coast field.
- **Up close, terrain:**
  - chunks of one mesh, finer near the camera;
  - real heights, 12 times exaggerated, rising as the camera comes down;
  - painted ground, forests as clumps of trees, snow by latitude, relief finer than the data where the land is rough;
  - water by depth with foam at the shore.
- **From afar, the portolan chart:** parchment sea, water lining, rhumb lines from twelve compass roses, inked coasts, realms washed on the paper. Between the two, the chart fades into the terrain.
- **The political map:**
  - borders that know their sides: subject bands in the overlord's color, the selected nation edged in gold, provinces lit under the pointer;
  - country-first selection;
  - curved names for realms, provinces and counties, each over its own band of zoom;
  - tooltips, a side panel (nation, or province and county with towns and landmarks), a top bar, the navy-and-gold theme with Cinzel and EB Garamond.
- **The bridge** mirrors who holds what each changed day and answers the UI's questions; names are placed again on a thread after conquests.
- **Numbers on the server:** the map loads in 0.9 s, its names in another second. A frame takes 3 ms, and the GPU 0.6 ms. While 500 conquests a half second are applied, the worst frame takes 13 ms (99 ms before names moved off the frame). The Android build runs on the emulator (SwiftShader) with the same picture.

## Step 4b: Map modes and the art pass

The user's feedback on step 4: one style that changes with zoom isn't enough; the chart looked digital and vivid; the terrain looked plastic, its forests spotted like a dalmatian; borders on the terrain should be thick in the realm's color, a vassal's with its overlord's color outside its own.

Result (29 October):
- **Three map modes**, each the same at every zoom, at the bottom right or on the keys 1 to 3: Terrain (the default), Political and Portolan.
- **The terrain:** the land's colors from NASA's Blue Marble graded toward the reference pictures; forests as a canopy with groves and crowns; fields in strips; rock, erosion gullies and snow in the mountains; beaches; rivers of 1000 AD; softer water; haze when tilted. Land cover is now at the map's full size.
- **Borders on the terrain:** a thick band in each holder's color on its side, a subject's overlord's color outside its own.
- **Political:** the terrain painted in the holders' colors from the county image, so the colors follow the relief (fill meshes lifted onto the heights folded over each other in the mountains).
- **Portolan:** vellum, ink coasts, rhumb-line networks built as the charts were, a painted rose, a scale of leagues, realms hand-colored along their borders, ports named square to the coast (great ones in red), hills in profile, castles with their holder's pennant, painted islands, the Red Sea red, shoals.
- **Numbers on the server:** over Europe the GPU takes 3.4 ms in the terrain mode, 1.7 political, 1.0 portolan; up close 0.4 to 0.6 ms. The pan's frame median is 2.9 ms. The APK is 130 MB (the full-size land cover).

## Step 5: The core loop, early

A lean economy (counties yield money and manpower), armies moving between counties, war with occupation and peace treaties that take counties, subjects and alliances, and an AI that plays it all. The slice: the Ottomans for ten years against their neighbors.

Result (29 October):
- **Content:** the map export writes each county's links (12,290: shared borders and four straits, with their lengths) into `data/content/links.json`; the rules gain tax, tribute, manpower, regiments, marching, sieges and truces.
- **The sim:**
  - the economy: tax and manpower from the people of the counties held and controlled, tribute to overlords, upkeep;
  - armies: raised, marched by the quickest way they may go, split, merged, disbanded; battles over days with morale, rough ground and a seeded roll; retreat or destruction; sieges and occupation; attrition and reinforcement;
  - war: declared on a bordering realm, the defender's allies joining; a score from occupation and battles; peace that takes counties (to the ally that occupies them, or the leader) or makes a subject, accepted by the score and war exhaustion; truces; nations that fall;
  - alliances against a common threat;
  - the AI for every nation the player doesn't play, deterministic and memoryless.
- **Tests:** each system on the tiny world; ten years of the whole world under the AI (about 95 wars, 1,700 battles and 90 peaces, in 3 s), replayed exactly, and the same seed playing the same game.
- **Godot:** army banners on the map with their paths, battles and sieges; occupied land striped; panels for a nation's purse and diplomacy, a war and its peace, an army, and raising regiments; news at the foot of the screen; the player picks a nation to play or watches. The game starts as the Ottomans (`-- --watch` to watch); `-- --war <dir>` plays the AI at top speed until the Ottomans fight, then takes screenshots.
- **The slice:** with seed 1483 the Ottomans attack Poland in 1489 and take a county, then fight Venice and its allies (Poland among them) from 1491 and take six Polish counties around Lublin in 1492. Their vassals fight beside them.
- **Numbers on the server:** the game runs about 1,100 days a second at top speed with every AI playing.

## Step 6: Marching that explains itself

The user's feedback on step 5:
- nothing on the map looks like EU5 or Total War: no towns, armies as flat plates;
- "the order refused, the army can't march to XX", and the game seems stuck;
- the AI attacks at random;
- starting armies don't follow the nations' real strength;
- armies should be trained from different kinds of units;
- there are no cities, and cities should grow, build, have walls and garrisons, train units, and yield money and men;
- resources are missing, and should have a map mode.

Steps 6 to 9 answer it before v1.

Result (29 October):
- **What happened:** the marching rule already held (an army enters only its realm, its allies', its enemies' and land no state holds), but a refusal never said why. Enemies behind a neutral realm, and islands, couldn't be reached at all. The Ottoman army can't reach 7 of its own counties across the sea, and Venice's 21 of 40.
- **No freeze was found:** a headless repro gave the Ottomans march orders for two years, at peace and at war, and every order moved its army or was refused at once.
- **Refusals name the cause:** the realm in the way ("the way to A Coruña crosses Kingdom of Hungary's land: ask it for military access, or declare war"), or the sea ("armies cross it only by the straits until fleets come").
- **On the map:** with one of the player's armies selected, the land it can't enter is dimmed. The tooltip gives the days to march there, or the reason it can't. A refused order shows in the news at once.
- **Military access:** asked for from a nation's panel, granted unless the asker fights one of the host's allies, ended by either side or by war; the AI asks when its enemy is out of reach.

## Step 7: Towns, buildings and resources

Result (29 October):
- **The sim:**
  - **Towns are state:** people, buildings, a construction and a garrison each.
  - **The economy:** learn-cc's economy and construction are ported and rebuilt from the towns up. Tax, manpower and production are summed over the towns.
    - Buildings earn by their town's people.
    - Needs go into a national stock; towns eat food, and go hungry without it.
    - Trade goods and spare needs sell.
    - Each nation's last month is kept in the state.
  - **Towns grow:** about 0.3% a year at peace (450 million people become 474 million in ten years), and faster with buildings.
  - **Walls and garrisons:** sieges are of the county's seat, lengthened by walls and stalled by a garrison until the besiegers are three to one.
  - **Building:** `Build` and `CancelBuild`. The AI builds once a month whatever pays for itself soonest. A town's possible buildings are worked out when the content loads, so ten years under the AI still take about 4.3 s.
- **Content:**
  - **Walls:** town walls, stone walls and a citadel (1,905, 393 and 13 towns walled at the start), barracks (manpower) and a university (tax).
  - **Income** scales with the town's people.
  - **Resources added where history puts them:** alum (Tolfa, Phocaea, Karahisar), saltpeter (Bihar, Bengal, Debrecen), sugar (Madeira, Cyprus), woad and indigo, merino wool, the silver of Kutná Hora and Schwaz, and Styrian and Swedish iron.
- **Godot:**
  - **Towns as models:** houses from Quaternius's Medieval Village MegaKit (CC0), put together by `tools/build_houses.gd`, set on the land in clusters by size, with walls, towers and keeps. About 150,000 models are placed in a quarter of a second, drawn in blocks with their simpler versions. They cost about 1.5 ms of GPU up close.
  - **A town panel:** people, walls, garrison, land, output, buildings, and what can be built with each button's reason.
  - **The resources mode** (key 4).
  - **The nation panel** shows goods and buildings in the budget.
- **Not yet:** storming walls, name plates with flags, stables and foundries (they come with units in step 8).

## Step 8: Armies of 1483

Result (29 October):
- **The roster:** seven units (levy spearmen, pikemen, archers, handgunners, light cavalry, men-at-arms, bombards) with local names. Armies keep regiments by unit and march at their slowest unit's pace.
- **Battles weigh the mix:** fire, shock and defence; horse in the open and against pikes; pursuit by horse; guns in sieges.
- **Training in towns:**
  - `Train` replaces `RaiseArmy`: money and men up front, done after the unit's days, joining the army standing there or forming a new one;
  - stables and a foundry are needed for men-at-arms and guns;
  - the AI trains in its three biggest free towns toward its region's mix, and builds the stables and foundry it lacks at its capital.
- **Starting armies:**
  - estimates for the 46 playable nations in `data/content/armies.json`, each with a note on what it stands for, for the user to review: the Ottomans 78 regiments, France 43, Hungary's Black Army 30, the Ming's northern armies 185;
  - the rest by manpower and tax in one of eight regional mixes.
- **Godot:**
  - the army panel lists regiments by unit and shows its pace;
  - the town panel trains, up to the town's limit;
  - up close, armies stand as figures (standard-bearer, foot, horse, guns) in their nation's color, bobbing as they march.
- **Costs:** ten years under the AI now take 7.2 s, and Godot's top speed is about 450 days a second, against 700 before. More, smaller armies are on the move.
- **Not yet:** imported soldier models (the figures are built from boxes), smoke and facing in battle, and generals.

## Step 9: Reasons for war

Result (29 October):
- **Claims:** cores on the land of 1483 that a realm has lost, and claims fabricated on bordering counties (100 ducats, a year, good for 25 years).
- **War goals:** a war is declared for a claimed county, or without a claim at the price of 15% war weariness. Claimed counties cost half in a peace, and the claims on what's taken are spent.
- **Anger and coalitions:** conquests anger the realms nearby, doubly without a claim, fading by 3% a month. A realm at 100% joins the defenders of any war the conqueror declares.
- **The AI:** declares only for claims, fabricates claims on weaker neighbors' richest counties, and has a seeded temperament (bold, middling or meek). Ten years of the world now bring 60 wars, each for a claim, against 95 before; the world test asserts both.
- **Peace offers:** an AI peace with a player is offered to them, at most once every 90 days per war, in a box at the top of the screen.
- **Godot:**
  - a nation's panel offers war for each of the player's claims on it, or without one;
  - it shows the claims and the nation's anger at the player;
  - a foreign county's panel can fabricate a claim.
- **Not yet:** claims shown on the map, coalitions that declare war themselves, opinion between nations.

## Step 10: Anatolia as it was in 1483

The user's feedback after playing steps 6 to 9:
- the borders and provinces in and around Turkey still follow the user's old learn-cc map (today's provinces grouped into 14 regions), so they look wrong for 1483: draw them as they were;
- running the game town by town is too complicated: go back to counties, with county borders shown in a polished way, not as white lines;
- the visuals are poor: panels are only text, and towns and armies look bad; make them look like a professional grand strategy game, by drawing them in code if the free packs can't do it;
- the AI feels odd, for later.

One step at a time this time, Anatolia first.

Result (4 November):
- **Provinces and counties from 1483, not from today's map:** the 81 provinces of today no longer shape anything. Each county is built from today's districts (972 in Turkey), so borders follow district lines, and they cross today's borders where 1483's did.
- **The holders follow worldhist.org's 1483 map,** district by district: each district goes to the state whose 1483 land covers most of it. A first draft weighed other sources (the TDV İslâm Ansiklopedisi, DergiPark) and left Bozok a Dulkadir island inside Ottoman land; the user judged worldhist's map right, so it rules.
- **64 provinces and 234 counties** in and around Anatolia (before step 10: 30 and 119), named as the Ottomans and their neighbors named them:
  - **Ottoman Anatolia:** the seventeen sanjaks of the Anadolu beylerbeylik in Bayezid II's register (Kütahya with Denizli as its kaza Lâdik, Hüdavendigâr, Saruhan, Aydın, Menteşe with Bodrum, Karesi with Bergama, Biga, Koca-ili, Sultanönü, Karahisar-ı Sahib, Hamid, Teke, Alaiye, Ankara, Kangırı, Kastamonu, Bolu), the Rum beylerbeylik (Amasya, Çorum, Tokat, Sivas with Gürün, Karahisar-ı Şarki, Canik, Trabzon with Arhavi), the Karaman beylerbeylik (Konya, Akşehir, Beyşehir, Larende, İçel, Aksaray, Niğde, Kayseri with Zamantı, Kırşehir), Sinop, Thrace's Edirne, Vize and Gelibolu, and the upper Euphrates: Bozok, Malatya with Darende, Arapgir and Divriği, Hısn-ı Mansur with Kâhta, Çemişgezek with Dersim, Kiğı and Çapakçur, Erzincan with Kemah, Bayburt and Kelkit, and Erzurum with Aşkale and İspir;
  - **Dulkadir:** Elbistan with Göksun, and Maraş with Andırın and Behisni;
  - **the Ramazanids,** the Mamluks' vassals (worldhist draws their land as the Mamluks'; the user's call): Adana with Karaisalı and Ayas, Tarsus with Korgos, and Sis with Kars-ı Zülkadriye and Tell Hamdun;
  - **the Mamluks:** Antakya, Ayntab with Kilis, Birecik and Rumkale, and Ruha with Harran, Suruç and Ras al-Ayn;
  - **the Aq Qoyunlu:** Harput, Diyarbakır with Siverek, Mardin with Viranşehir, Hısn Keyfa, Bohtan, Bitlis, Van, Hakkari, and Bayezid with Karakilise and Hınıs; Erivan gains Iğdır's plain (Sürmeli) and Şüregel (Ani's side of the Arpaçay);
  - **Samtskhe:** Tao-Klarjeti (Artvin, Ardahan, Oltu, Tortum) and Kars with Kağızman and Pasin (Köprüköy with it: the Aras valley between Pasinler and Horasan, through which worldhist's Samtskhe runs).
- **Across today's borders:** Kilis with A'zaz and Afrin, Birecik with Jarablus, Suruç with Kobani, Harran with Tell Abyad, Ras al-Ayn on both sides, Nusaybin with Qamishli, Cizre with al-Malikiyah, Antakya with Harim, Edirne with Dimetoka, Şüregel with Ani and Gyumri's plain; Amasia goes with Kartli's Lori.
- **How:** `subregion-splits.json` names each county's districts and province, unit by unit; the towns and landmarks of the old provinces moved to the county they stand in, and 15 small counties got their chief town.
- **No scraps of land inside others, worldwide:** cutting units between seeds left 9,349 stray pieces (256,000 km²) of counties inside their neighbors' land (land the districts don't cover went to the nearest seed even when its county lay elsewhere: a Dulkadir scrap inside Adana, a piece of Sis's Ayas inside Adana, Yahyalı cut off from Karaisalı). `map:build` now hands each stray to the county it borders most, before provinces are made of counties (`subregions.ts`, `dropStrays`). It never moves land a content town or landmark stands on (within 3 km), and a piece of 1,000 km² or more only if it is enclosed and only within its realm. Twenty-three towns stranded in such slivers moved to the county around them where the realm stays or worldhist agrees (Padang to Pesisir, Nafpaktos and Missolonghi to Aitoloakarnania, Tinnis to Sharqiyah...). Tbilisi, which a strip of Gardabani cut off from its own county, gets Gardabani and Rustavi. What remains detached is history (Venice's ports, Avignon, Montferrat, Tlaxcala, Ceuta and Tangier, Scania), land across a strait or a lake (Üsküdar), or one of 105 big pieces that are a matter of who held them, left for their own regions' turn.

## Step 11: Counties are the smallest unit, run from their province

The user's call after step 10's borders: "Remove the towns under counties. Counties are the smallest units now. Even, we should consider it like provinces are the main unit, counties are part of the province management." Asked, they chose buildings in each county, run from its province's panel, and one settlement per county on the map.

Result (4 November):
- **Towns are gone.** Their 14,449 entries folded into their 4,650 counties: each county has its seat (its capital town's place), its people (its towns' together), building slots (2 to 12, from its towns'), a harbor where it had a port (1,231) and its towns' resources at the richest one's richness. A province's capital is a county.
- **Counties are state** (`crates/sim/src/counties.rs`, from `towns.rs`): people, buildings, construction, training, walls and garrison. A siege is of the county's own walls. Orders build and train in a county.
- **The economy kept its size:** tax and manpower are the same; building income, goods, coin and upkeep were retuned so the world earns what it did (Venice 13% less, the Ottomans 28% more, the rest within 15%), and 1,698 counties start walled (428 with stone walls, 17 with a citadel). Ten years of the AI: 61 wars, 81 sieges and 59 counties changing hands, against 59, 85 and 51 before.
- **The province panel:** its counties, the capital first, each with its people, resources, walls and buildings; the one clicked unfolds with its land, output and Build and Train menus (greyed items say why). The province is outlined on the map, its county borders drawn clearly, the clicked county edged in gold.
- **The map:** one settlement per county at its seat; the chart's castles, port names and the resources mode's symbols come from the counties.

## Step 12: An interface of the age

The user's list asked for professional visuals: panels, settlements and armies, one at a time, panels first. The model is EU5's interface.

Result (4 November):
- **Banners:** all 249 nations' heraldry is painted in Godot (`ui/banners.gd`) and shown wherever a nation is named.
- **The top bar:** readouts with symbols and their monthly change, and the wars as crossed swords that open the first.
- **Framed panels** with banner heads, ruled sections, chips and bars:
  - the province's counties as cards with their slots as tiles, free ones opening the Build menu;
  - the nation's treasury line by line, its army and manpower, its diplomacy as buttons with symbols;
  - the army's regiments as cards;
  - the war's score in the two sides' colors, with both sides' banners and losses.
- **The rest:** the peace offer framed with the offerer's banner; the news at the bottom right with banners and symbols; the tooltip with the holder's banner; the map's modes as buttons with symbols.
- **The sim's numbers:** a county's tax and manpower come from the sim (`economy::county_yield`, which the ledgers now use too).

The user's verdict (5 November): "better, but not close to the quality I imagined": flags single-coloured on the phone and not realistic, panels without a sense of the age, text on buttons, everything in one panel, a top bar; and no opening screen or full screen. Redone (5 November):
- **Banners** are each nation's arms of 1483 with their sources (step 12's first commit): heraldic figures from Wikimedia Commons and drawn ones, drawn by `scripts/flags/`, shown through a cloth shader.
- **The look:** vellum with rhumb lines in gilded frames, leather title bands, gilt medallions and tiles for everything clickable, symbols named on hover or a long press.
- **The layout:** the realm's banner top left opening its pane with seven tabs; a side pane for what's picked, with tabs; an astrolabe for the time top right; the map's modes folding out bottom right; news slips at the foot.
- **The menus:** an opening screen over Uccello's Battle of San Romano, New Game with a realm picker, saves and loading, settings (full screen by default), credits, and a game menu.
- **Content:** every nation's government, house, religion and culture of 1483.

## Step 13: One coast, and flat maps

The user's call after step 12 (6 November), with four screenshots of an island at the closest zoom: borders didn't follow the coasts, and the political and resources colors were blocky and pale where they met the coast and at borders. They asked for the portolan mode to go (its look to come back as the fog of war over what a nation doesn't know), and for every mode but the terrain to be a plain flat map, lighter to draw.

Result (7 November):
- **One coast.** The terrain's shore is where the coast field (a pixel is about 5 km) crosses 0, and the counties' shapes were finer than that, so up close they wandered off it, and the colors came from the county image's square pixels. `npm run map:export` now traces the field's outline (`scripts/map/conform.ts`) and cuts the counties to it, giving land the field has that no county covered to the nearest county; the coarser levels are simplified from the cut shapes. Borders, fills and the terrain's shore are now one line at every zoom.
- **Flat maps:** the political and resources modes draw the counties' shapes filled (`map/fill.gdshader`) over a flat sea (`map/sea.gdshader`), with no relief, forests, houses or soldiers; colors and borders meet exactly. They cost a fifth of the terrain's GPU time up close.
- **The portolan mode is gone,** with the chart's hills, castles and port names; its sheet (`map/chart.gdshader`) is kept for the fog of war.
- **Content:** Balvi's seat was in Gulbene's land; it's at the town now (the export now lists any seat off its county's land).
- **Then, the flat maps' look** (the user, on seeing them: "too simple"; they asked for a little more map up close, and for coasts of earth going under the water instead of a black line): the land's rim is earthy and the sea goes on with it as a brown shallow fading into clear water; up close a soft relief, a paper's grain and three water lines along the coast (read as a B-spline of the coast field, so they curve smoothly) come in. From afar the maps stay flat and clean; they still cost about a quarter of the terrain's GPU time.
- **Then, softer** (the user: the earthy coasts looked muddy; more relief, at the coasts above all; political colors paler, as overlays on the portolan chart's base): the rim is lighter and narrower; the coast is shaded as land rising from the sea, with its shadow on the water; the relief comes in from mid zoom, stronger; the political map is the chart's vellum with each holder's color washed over it.
- **Then, clearer** (the user: neighbors looked too alike, highlights barely showed; borders larger up close in every mode; rivers more like water, with smoother turns): 117 nations' colors re-picked so neighbors stay apart as shown (`npm run content:colors`); the selected nation, province and hovered province shown by a stronger wash; borders and bands widen as the view closes in; rivers smoothed into curves, wider, deeper down the middle. The user also reported the resources map lagging badly on their laptop: next.
- **Then, on the ground** (the user: no thick white line around highlighted provinces; borders not thicker, but drawn onto the soil, not like lines on a digital map; rivers more exaggerated, with their own irregular shape, and natural springs and mouths): the widening is gone; lines and bands are multiplied into the ground as ink and dye, ragged and uneven, one coat a pixel (the stencil); what's picked is lit on the land itself; rivers are one course per river, relaxed and smoothed, wandering and uneven-banked, thinning to their springs and opening into their mouths.
- **Then, wider bands and true mouths** (the user: the ink-soaked borders are right, but the country bands can't be seen, "make them much wider"; the river mouths look "toy-ish and fake" beside satellite pictures): the terrain's bands are about three times as wide; rivers meander, darker, and meet the sea as a channel through the beach, widening only a little, not as a flared horn.
- **Then, rivers as water and solid bands** (the user: spikes on the rivers; rivers too wide, cutting the land into islands; borders that follow rivers crossing them constantly; rivers unlike the map's other water; the terrain's bands transparent and inky where they should be solid, the political map's colors, and shrinking with the land): rivers about their true width, drawn on the borders they run along and over the lines, with the map's own water; no more folding strips or meanders swung into them; bands solid, political colors, 0.3 map pixels wide.
- **Then, rivers into their waters and smooth bands** (the user: river pieces like rods on the ground, rivers that cross a lake and end a few pixels later or pass it by, mouths that should be one piece with the sea, as the Rhine runs through the Untersee and the Obersee; heavy spikes in the bands, which should be wider and look better, after EU5): the dam reservoirs Natural Earth files as lakes (38 named in `data/map/lakes.json`, and any whose name says so) are left out, so the Euphrates, the Dnieper and the rest run as they did in 1483; rivers are cut to the map's shores, stray pieces dropped, ends drawn on to the shores they stop short of, mouths turned to the water's own; borders smoothed, strips joined round outside turns and edge to edge at junctions, bands 0.5 map pixels with a rim of the holder's full color. The resources map's lag is still next.

- **Then, one water, true bands, flat ground** (the user: "Just merge the river with the lake! ... they are both WATER"; river tips around the lakes; cuts and weird shapes in the bands, their lines thicker in places; the overlord's band drawn inside the realm; "I don't want to see anything skewed anymore"): rivers are cut to the lakes they run by as well as the waters they enter, drawn on to their shores, and run on into the water as one piece with it, in the water's own color; long straight stretches of Natural Earth's coarse lines are given bends; the bands are drawn anew (`bands.rs`, `band.gdshader`: each pixel from the piece nearest its border), a realm's band only on its outer border, a subject's own band half as wide; the borders' smoothing no longer drags junctions along ruled borders into spikes; slivers of a county between its neighbors go to them (`splitPinches`; Kuznetsk's seat moved off an exclave onto its land); the ground is flat in every mode.
- **Then the start moved to 1 January 1490** (the user's word, 13 November): the sim's calendar, the content and the docs. Tver, Vyatka and Cyprus are gone as nations (246 now, 45 playable: Kazan is Moscow's subject since 1487); Kilia and Akkerman are Ottoman, Lower Austria with Vienna is Matthias's, Granada is down to its city and the Alpujarras (Guadix and Baza a new Castilian province, Loja with Málaga), Gran Canaria is Castile's; England's house is Tudor, Rome's Cybo, Bengal's the Habshi, Vijayanagara's Saluva; the armies' notes name the rulers and wars of 1490. docs/design.md lists it, and what was left as it was. worldhist.org's own 1490 map differs from its 1483 one only in Cyprus, Tver, Austria and the Deccan, so the rest is from the dates themselves. The AI's ten-year test allows up to 85 wars (57 to 77 over five seeds in this world; the limit was 70).
- **Then the borders of 1490 were redrawn after TimeMap's atlas** (oldmapsonline.org's history map at 1490, from the user's 28 screenshots, 14 November), and again after the user's review the same day: Granada whole, the Morea Ottoman, Avignon French, Artois the Netherlands', Siwa the Mamluks', the Wa Hills Hsenwi's, the Irish lords and the daimyo kept, twelve American states added. Then the Ottoman, Mamluk and Aq Qoyunlu borders as the atlas has them (Ramazan and Dulkadir gone). 23 nations went and 19 came (242 now, 45 playable; 1,281 provinces). The rules are in design.md ("The borders of 1490"); the tools and each county's state on the atlas are in `data/map/staging/timemap-1490/`.
- **Then the ground rose again, gently** (the user, 14 November: the visuals' beautification is unfinished, and other games look 3D with nothing skewed; "do whatever order you want"): the terrain is raised by a relief made for it (`npm run terrain:export` writes `relief.i16.zst`: the heights smoothed, high ground pressed down, level along every shore), the fine heights only shade it, and the bands no longer depend on the ground's depth. The political and resources maps stay flat. On trial: the user judges it on the phone.
- **Then the camera turns and tilts** (the user, 14 November, on the relief: "looks good for now"; a camera angle "so we can feel the 3D better"): a right drag turns and tilts it, two fingers twist and tilt it on the phone, Home brings north back.
- **Then towns that belong to the land, on trial in northern Italy** (the user, 14 November: "let's try the first step in one region, first. If we agree for everything, then we can build it for all the world"): towns laid out by `crates/mapmesh/src/towns.rs` (rows of small houses along streets, grown over the flat ground of their county in outlines of their own, walls that follow them, churches, a hall, gates, towers, piers, trees), on ground they have cleared. Walls now start by a county's people, not at province capitals: town walls from 75,000 (1,104 counties), stone walls from 250,000 or at a nation's capital (565), a citadel from 1,200,000 (17); 1,686 walled in all, as many as before (1,706).
- **Then one port city, designed** (15 November; the user refused the trial towns: "I see only a bunch of orange roofs and some cheesy shapes ... Do some creative design work ... Let's do only a good looking big coastal city, then we can move on"): Genoa as one mesh from `crates/mapmesh/src/city.rs` (blocks around courtyards along the shore, cathedral, palace, castle, arsenal, quay, piers, mole and lights, ships, walls and gates, plots and roads), with patterns and shadows drawn by its shaders. The trial towns' code is gone; every other seat is drawn as before. The walls' rule by population stays.
- **The port city, again** (15 November; the user: "Looks much better now, but it can be much much better", with nine notes): photographed surfaces with their normals in place of flat color (`npm run city:download`, `city:build`), warm earth, cobbles and brick paving in place of gray ground, thicker and higher walls with great towers and gatehouses, precincts for a cathedral under a dome, a palace, a citadel, a market, a domed church and friaries, monuments, an uneven outline that keeps to the county, fields as cells with hedges that fade into the wild, villages with their churches, roads to them, windmills; army figures off until their step. Drawn at 1.3 (from 1.7) with the camera down to 12 (from 16), so that Genoa fits its county.
- **The port city, a third time** (15 November; the user: "WOW! You did a great work here ... let's look at what we can improve"): fields as holdings of every size cut into strips, with no borders; suburbs outside the walls before the country; villages of farmsteads with church, well, granary, stable, smithy and mill; a harbor closed by two moles from the walls' sea towers with a mouth between, a wider basin, stone piers with cranes and goods, timber jetties, the arsenal's basin; ships rebuilt as hulls with castles, sails set or furled, oars; trees in clumps, groves and coppices; no county tooltip and no army banners for now.
- **More suburbs, fuller clumps** (15 November; the user: "Splendid! Looks awesome! Only, add more suburbs and make tree clumps with more trees"): suburbs out to 1.4 map pixels past the walls in up to eight rows, along the shore beyond the walls' ends too, with kitchen gardens, orchards and a parish church, and longer rows of houses along the roads; the fields and villages begin beyond them. Clumps of six to a dozen trees, the tallest in the middle; thicker coppices.
- **Suburbs planned, roads to the towns around** (15 November; the user: "The suburbs doesn't look like a natural growing, they look like randomly scattered buldings again", with seven notes): a road around the walls with houses facing them; main roads routed over the land to the neighboring towns (Godot passes them in), streets of houses along them thick near the gates and thinning out, gardens in strips behind, lanes between the houses to back lanes with a second row; a market before a gate, inns, suburb churches, a friary, a ropewalk, villas in walled gardens, a green, kitchen gardens and orchards; no bare patches under houses; fuller tree clumps inside the walls.
- **Great roads, suburbs across borders, more villas** (15 November; the user: "There should be more suburbs around the main road heading towards Piacenza", "put more of those" villas, suburbs and villages "can be continuous between neighboring counties", and "The main major roads must be designed to connect the major cities ... The roads must follow the earth shapes, they are not random rods on the table"): great roads join the great cities through the towns on their way, lesser towns hang on them; roads climb gently, take the passes, bend round rough ground and share their way where they go together; suburbs, villages and fields go on into a neighbor's county along the roads to its seat; longer streets along the main roads; villas out along the roads and the coast, the greatest with towers, avenues of cypresses to their gates.
- **Thinner, see-through border bands** (15 November; the user: "make the bands thinner", the subject's width for the realm's and the subject's thinner by the ratio, "kind of an overlay, paler, so we can see what's beneath it"): a realm's band half as wide as before and a subject's half that; both laid over the ground at 40% (their rims at 85%), drawn in two passes so overlaps never darken.
- **Towns of northern Italy, part 1: the roads and the coast** (15 November; the user: "Everything look perfect. Let's move on", choosing northern Italy first): one road network for the region (great roads between the great cities through the towns on their way, lesser towns hanging on them), found once at load; the seats by the water (Nice, Imperia, Savona, Genoa, Chiavari, La Spezia, and towns on the lakes) built the Genoa way as great as their people, with walls as the sim has them, on the bridge's threads as the camera comes near; neighbors' suburbs meet along the roads between them. Part 2, the inland towns (Milan, Pavia, Turin and the rest), next.
- **Then, full towns and earthen roads** (the user: "some city centers, such as Chiavari, look like empty, but they got crowded suburbs"; roads "shiny ... artificial", to be soil roads): a town's depth is measured from its real waterfront, so a small town's core is whole; suburbs grow with the town (a short street outside each gate for a small one, Genoa's as approved); roads are one strip of trodden earth with ragged verges and ruts.
- **Towns of northern Italy, part 2: the inland towns** (16 November; the user: "Yes, go!"): every inland seat of the region built after a study of the Po plain's towns: walls all around, a Roman grid at the heart of the plain's towns with the market on the forum and the commune's hall and the cathedral beside it, porticoes along the main street, brick walls, castles, churches and towers, hill towns along the slope with their castle uphill, river towns on their bank with bridges over the river (the rivers as drawn keep the houses off; Pavia's main bridge roofed over), Milan with its moat, its castle on the walls and its Duomo still building. Towns share the land about their seats by nearness. Trees apart from buildings and drawn only near the camera, as are shadows, ground and far towns, so the GPU holds.
- **Towns at four times their size, the land twice as fine** (16 November; the user: the towns were "huge ... almost will touch to each other by their walls", "get much lower the exaggeration of the cities, but add much more zoom", and then "16384 everywhere"): towns drawn at a third of their length (about four times true size), the camera coming three and a half times closer, the terrain at 16384 x 8192. The GPU over Milan fell from 16 ms to 7.5. The phone build is left aside (the user is on an iPhone); an iOS build is for later.
- **All of Italy** (16 November; the user: "continue where we left off"): every seat of Italy and its islands built as a town, less Venice (its own step, on its lagoon), each in its region's style (Liguria's plaster, the Po plain's brick, Tuscany's golden stone and striped marble, Rome's brick and tufa, the south's pale stone and whitewash), with Florence's dome, campanile and Palazzo Vecchio, Pisa's leaning tower, Naples' castle on its harbor and Rome's walls about its vineyards and ruins, the Colosseum, Castel Sant'Angelo and Old St Peter's.
- **Then, each region's own stone** (the user: "Do you keep doing research to pick the right architectures and right materials for the texture? It's too important"): photographed surfaces for the stones Italy's regions were built of, in place of Genoa's re-tinted: Tuscany's pietra forte and flagstones, the Po plain's and Rome's old brick, Rome's travertine squares, the south's yellow tuff, whitewash and lava-stone streets, and white marble under the churches' stripes.
- **Venice on its lagoon** (16 November; the user: "Keep the good work!", then "This looks nothing like Venice! Do not build it directly inside the sea"): its islands traced from the user's satellite views as they were in 1490, land cut by the Grand Canal and the rii, a channel off the mainland's shore; Mestre facing them as its walled waterfront quarter on the mainland, the Canal Salso through it, the mainland's roads ending at its gates; St Mark's, the Rialto, the Arsenale, the friars' churches, the Giudecca, San Giorgio, San Pietro, Sant'Elena, San Michele and Murano; its own photographed plaster.
- **Fixes of 19 November** (the user, with the camera down to 1.0: towns "too close to the ground"; bridges "on land/road"; houses "at the foothills of mountains were buried"; then, with screenshots, "Both bridges and buried/skewed houses are not fixed"): towns drawn out to 70 map pixels; the towns' rivers found among all the rivers as drawn, so their meanders match, and bridges laid from bank to bank across the drawn water at the roads' crossings, none along a bank; houses stood on the drawn relief (they had been stood on the unsmoothed heights), their lower sides on stone footings. Then the relief with its mountains' shape: ridges and valleys kept down to a few kilometres, slopes up to 50°, taller, the ridges hiding what lies behind them, names floating over them. Then towns on level ground (the user: "making all city areas flat"): each patch a town built on levelled at the mean height under it, ramped back to the land at its edge. Next, markers for the towns at far zoom.
- **Towns grown from their heart** (20 November; the user, on the towns after the flats: "Our city settlement plans look weirdo for real ... I told you a road surrounding the wall ... Now, you build all the cities on that outer road", "Cities build around the center and grow toward the outside in time", and "you have a wrong presupposition that city walls cannot be on a river"): their list split into review steps (1: town plans and walls on rivers; 2: roads and fields, the ground close up; 3: forests; then the markers at far zoom). Step 1 done: inland towns laid out on the cost of growing from their heart (`city/inland.rs`), as great as their people (Milan some four times Lodi's width), dense at the heart and opening into gardens toward the walls, outlines of their own, borghi out along the roads from the gates, the fields up to the walls; quarters across the river at the bridgeheads inside the same walls (Florence, Pisa, Pavia, Verona); the Roman grid at the heart of the plain's great towns; villages on the roads; no road round the walls, at the ports too. Houses and walls keep off the river's water as it is drawn, no further.
- **Still to do for the visuals** (the user's list of step 12 was panels, settlements and armies; their notes of 14 November), each its own step:
  - **Towns that belong to the land, everywhere:** once the trial's look is agreed, the same for the whole world, and in each culture's way (the user's idea: nomads' tents, say, for some peoples of the Americas).
  - **Forests with depth:** the dense forest's shape is right, but it lies like a carpet; it should stand.
  - **Roads** of different sizes and shapes joining the towns (the user's "maybe").
  - **Armies:** real soldier models in place of the figures built from boxes.
- **Later: unions** as a political unit (the Kalmar Union, Castile and Aragon, and the Empire, whose members are not exactly subjects): the user's idea of 14 November.
- **Towns as one, and havens of their coasts** (20 November; the user, on the towns grown from their heart: "Why are some cities skewed??!!", "You say 'Walls take the river in', but it's a total lie! ... Just make it one piece, one single continuous wall", "Why are there rectangle shapes small towns?", and "you build all the breakwaters same"): every house square to its street (houses cut askew by slanting block ends had looked skewed though the ground was level); one circuit of walls round all a town's quarters and over its river on arches between two bank towers; small towns (and small ports, with their boats on the beach) laid along their streets from a piazza on the main street instead of in blocks round a square; each port's haven as its coast makes it (an inlet's chain, a bay's one mole from its open hand, an open rocky shore's two moles, a low shore's porto canale).
- **Both banks alike, and the country closer** (20 November; the user, on the towns as one: skewing, small towns and havens "much better, well done", but Verona, Florence and Pavia "almost empty at the one side of the river. Since both sides are the same city, they should be equally developed"; the walls "left one side open on the river. Just close it ... Also put gates there, so boats can pass under control"; "the villages are too far from the city"; the suburbs "too perfectly aligned with the roads ... the rest can't be empty"; bridges that seen turned "look like ending in the middle of the river"): a town grows from both banks at once, the quarter across built in blocks as the old town is, with its own square and great church; no turn of the walls in the water, so the walls go over the river at both ends, with a water gate (a tower over the channel, its portcullis half raised) on each crossing; wide gaps, wedge blocks and the Roman grid's edge no longer left empty; villages close by; houses along the roads standing each its own way where the street thins, and the outskirts between the roads filled with houses, farmsteads, paths and kitchen gardens (coastal towns too); a bridge and a water wall each stand on both their banks (not hung level from the higher one) and reach on to dry ground.
- **Towns in order, bridges square** (20 November; the user, on both banks: "The cities look really weird, pull yourself together! ... Especially, Verona look so weird, there is no order at all! The city settlements must be organized, there should be rows, blocks, etc. Also bridges should meet the closest point across the river, diagonal bridges do not make sense"; "The rest is mostly fine"): the wedges of blocks about each quarter's heart gave way to one grid for the whole town, rows of blocks between straight streets inside all its walls, its main streets through each quarter's heart, its great buildings each filling cells of the grid with their forecourts; one bridge from the heart square across the river where it runs nearest, the town's roads over the river by it; every bridge square across the stream, the roads turning to meet it.
- **Roads, fields and the ground up close** (21 November; the user, on the towns in order: "Looks much better now, go on with step 2"; their notes of 20 November: "Roads around the cities look weird. There too many roads, make them simpler. Also, after flat cities, some roads became unrealistic, for example, some directly goes upward to react the city. Instead, we should create some 'natural' looking paths for them", "Fields also look very weird. They should be much more organized and uniform. Mostly they should be rectangular, but varying sizes. Some properties must be around or in the fields", and "the tiles and the brick like pattern on the ground. Can we make the ground consists of natural continuous colors?"): roads climb on the ground as it is drawn (raised some twelve times), easy up to 5 in 100 near a town and 8 for the great roads and dearer fast past it, so they slant and bend up the slopes, and near a town on the ground as the town levels it, so they come up to it along its bank; the borghi lost their back lanes and the outskirts most of their spurs, lanes are fainter, roads a darker earth. The country is laid out as it was (after Sereni, the plain's centuriation and piantata, Tuscany's poderi, Lombardy's cascine and Lorenzetti's countryside): squares on the town's grid cut into holdings of every width, each in long strips of every crop, rows of pollards with their vines along the plain's strips, olives elsewhere, a farmstead in many a holding's corner (a cascina round its yard in the plain, a podere's house with its dovecote tower elsewhere), the edge fields fading out whole into pasture and wood. The terrain's fields drawn as rows of bricks gave way to the land's own colors drifting softly, and the grain of meadow and earth photographs up close.
- **Natural first: fields that follow the land, roads as a net, a tracker** (21 November; the user refused step 2's look: "everything in this terrain mode, and in general in this game, should look natural while following the game atmosphere. It's more important than anything"; fields "a little trapezoid like, but mostly close to the rectangle", aspect between 1 and 3 with p50 2, never over a road, following rivers, lakes, roads and land-forms, their background the plain's colour; roads "like a net" of every size, "very tiny paths" to houses, every near town joined, forks; and a Jira-like tracker with agents per task): the look rules are in CLAUDE.md for every agent. Roads are five ranks (strada maestra, strada, via vicinale, carraia, sentiero) over a Gabriel net of all seats and lanes between hamlets across the open country, forking on shared ways, eased to a turning radius by rank, drawn above every field and as soft lines far off. Fields (`city/country.rs`) are laid between the ways, the water and the slopes: farmsteads first by the lanes with their tracks, then fields fronting the ways and following them, water meadows along the rivers, contour bands on slopes, the old grid only on the Po plain, holes filled by oriented-box splits; aspect drawn about 2 and kept within 1 to 3, corners and sides a little off true. Their colour is the plain's own (shared with the terrain through `land_color.gdshaderinc`), tinted by the crop. Town trees, which a visibility-range bug had never drawn, now show, with a cheap far set. A look audit of 39 views gave 32 findings, now tasks in the tracker (`tools/tracker`, `scripts/task`).
- **Next:** the user's verdict on the fields and roads; then their order of the tracker's tasks (step 3, forests with depth, was next).

## Step 14 (next): The fog of war

What a nation doesn't know lies under a faded portolan chart: each nation's knowledge of the world in 1490, and how it grows. Brought forward from M9's terra incognita at the user's word. The sim's half is built (P-57): the spheres of 1490 in `data/content/knowledge.json`, the bitset in the state, its growth by armies, conquest, war, alliance and trade, the AI bound by it, and the bridge's `SimHost.knowledge()` for the player's nation. What remains is the chart drawn over the unknown on the map.

## v1

- **M6: Pops and unrest.** Culture and religion groups per county, growth, migration, conversion, assimilation, revolts. New content: each county's culture and religion in 1483, written with checkers and reviewed by the user.
- **M7: Markets and trade.** A market per province with prices, trade between markets along land links (goods and buildings come in step 7).
- **M8: Knowledge and infrastructure, lean.** The field graph with the fields of 1483, their endowments, investment and practice, and what v1 needs unlocked (ships that cross oceans, bastion forts).
- **M9: Seas and discovery.** Sea zones and coastal waters, fleets, naval battles, sea routes, terra incognita and its 1483 content, exploration, colonies.
- **M10: The whole world.** All 46 playable nations, the AI for every system, 249 nations at top speed on the laptop and the phone, and a balance harness.
- **M11: Polish.** The art pass on the chart and the terrain, the UI pass, saves and settings.

## After v1

Rulers and heirs; movements and events; new fields of knowledge emerging, and the eras beyond the age of sail; the art beyond the map (3D cities, units on the map); touch layouts and an Android release; Steam and Play Store builds; perhaps multiplayer.
