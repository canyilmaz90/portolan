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

## Step 5: The core loop, early

A lean economy (counties yield money and manpower), armies moving between counties, war with occupation and peace treaties that take counties, subjects and alliances, and an AI that plays it all. The slice: the Ottomans for ten years against their neighbors.

## v1

- **M6: Pops and unrest.** Culture and religion groups per county, growth, migration, conversion, assimilation, revolts. New content: each county's culture and religion in 1483, written with checkers and reviewed by the user.
- **M7: Markets and trade.** Goods, a market per province with prices, trade between markets along land links.
- **M8: Knowledge and infrastructure, lean.** The field graph with the fields of 1483, their endowments, investment and practice, and what v1 needs unlocked (ships that cross oceans, bastion forts, buildings).
- **M9: Seas and discovery.** Sea zones and coastal waters, fleets, naval battles, sea routes, terra incognita and its 1483 content, exploration, colonies.
- **M10: The whole world.** All 46 playable nations, the AI for every system, 249 nations at top speed on the laptop and the phone, and a balance harness.
- **M11: Polish.** The art pass on the chart and the terrain, the UI pass, saves and settings.

## After v1

Rulers and heirs; movements and events; new fields of knowledge emerging, and the eras beyond the age of sail; the art beyond the map (3D cities, units on the map); touch layouts and an Android release; Steam and Play Store builds; perhaps multiplayer.
