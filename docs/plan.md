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

## Step 3: Foundation

The repo's skeleton (the Godot project; a Rust sim crate with no Godot in it and a bridge crate; learn-cc's pipeline ported), the deterministic core in Rust (randomness, fixed-point, hashing, the calendar, saves) with golden tests, and automatic checks.

## Step 4: The world of 1483 in Godot

The political map at learn-cc's level (country-first selection, subject bands, names on the land, tooltips, the side panel), the terrain map with real heights and painted ground, the camera with tilt; desktop and Android builds.

## Step 5: The core loop, early

The economy, armies moving between counties, war with occupation and peace treaties that take counties, subjects and alliances, and an AI that plays it all. The slice: the Ottomans for ten years against their neighbors.

## Later

Population, trade, technology, a deeper AI; the art pass (3D cities, units on the map, trees, water); the 1483 content (towns, populations, landmarks); phone and tablet layouts; Steam and Play Store builds.
