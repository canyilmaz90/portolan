# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Purpose

Portolan is a real-time-with-pause grand strategy game on the real world map: 1 January 1490 to world domination, with the look of EU5 or Total War's campaign map (no battles). It runs on Ubuntu first and Android later. Claude writes the code and explains key decisions; the user steers.

`docs/plan.md` is the action plan and the roadmap. `docs/design.md` is the design; read it before any structural change, and update it when a structural decision changes.

## Where things come from

`/home/can/dev/learn-cc` is the archive this game grew from. Its map and terrain pipeline, map data and the 1483 content were copied here in step 3; its `docs/lessons.md` holds what we learnt there: read it before a structural decision. Port by copying and adapting; never depend on learn-cc at build time.

## Map and content

- `build/map/` and `build/terrain/` are built by `npm run map:build` and `npm run terrain:build` (gitignored); `npm run map:export` turns them into what Godot draws, `godot/data/map/` (and the counties' links for the sim, `data/content/links.json`: run `npm run content:build` after it), and `npm run terrain:export` (after it: it reads the coast and lakes) resamples the raw rasters into `godot/data/terrain/`, twice as fine as the map (16384 x 8192; `TERRAIN_DETAIL=1` for the map's own size); run `godot --headless --path godot --import` after it. Never edit those by hand. Change the sources in `data/map/` (region CSVs, sea-zone seeds, strait overrides, remote-island decisions, place-name fixes, lake rules), then run `npm run map:build && npm run map:check && npm run map:export`. `map:draft --force` regenerates the region CSVs and destroys hand edits. The raw sources (`data/raw/`, 5.5 GB, gitignored) come from `npm run map:download` and `npm run terrain:download`; `map:build` also needs `npm run map:districts` once.
- `map:build` reads the content's county seats, harbors, landmarks and province holders: it never moves land under them when it drops counties' stray pieces into their neighbors (`dropStrays` in `scripts/map/subregions.ts`), and moves big pieces only within a realm. After editing those, rebuild the map before `content:check`.
- Game content lives in `data/content/` (rules, resources, buildings, the faiths and peoples (`religions.json`, `cultures.json`), one file per nation (its arms, government, house, religion and culture of 1490), one per province of 1490 with its counties, each with its seat, people, slots, harbor, resources and landmarks: counties are the smallest unit, there are no towns). Content and the sim say province and county; the map pipeline and `meta.json` say region and subregion, with the same ids. `crates/content` owns the content's format (its serde types are the schema; `npm run content:schemas` writes `data/schemas/` from them). `npm run content:colors -- --write` re-picks nations' map colors so neighbors stay apart as the political map shows them (washed over the vellum): run it after adding nations or changing the starting borders. After changing content, run `npm run content:check` (the format and references, then the map: provinces and counties as drawn, seats and landmarks on their land, harbors on the sea) and `npm run content:build`, which writes `godot/data/content.bin`; a test fails while that file is out of date.
- To regroup regions, don't hand-edit CSV rows. Write a staging CSV (`adm1_code,region_id,region_name`) in `data/map/staging/`, check it with `npm run map:groups -- <file> --scope <ISO,... or scope.tsv>` (run `npm run map:units` first), then run `npm run map:apply -- <files>`. Subregions are the CSVs' `subregion_id,subregion_name` columns, drawn through the same flow.

## Architecture rules (agreed so far)

- The simulation is a Rust library with no Godot in it: headless and deterministic (the same seed and the same orders always give the same game: seeded randomness only, integers in state, no wall clock), tested with `cargo test`. Godot reaches it through a thin bridge.
- Godot draws, takes input and shows the UI; every game rule lives in the sim.
- Tool versions are pinned: Godot 4.7.2 (`godot` on the PATH) and Rust stable via rustup.

## Workflow

- Each county's settlement is drawn with models built from Quaternius's Medieval Village MegaKit: `npm run models:download` fetches it into `data/raw/models/`, and `npm run models:build` writes `godot/map/models/*.res` (committed). `npm run content:icons` writes the game-icons.net symbols the content names and the interface's own (its `UI` list) into `godot/ui/icons/`.
- Each nation's banner is its arms of 1490, blazoned in its file (`flag`: field, division, ordinaries, charges, parts, inescutcheon, and the `source` that attests it, or "devised:" and why). `npm run flags:download` fetches the heraldic figures from Wikimedia Commons listed in `data/flags/charges.json` (each with its author and licence) into `data/raw/flags/`; figures drawn for Portolan are in `data/flags/drawn/`. `npm run flags:build` draws `godot/ui/flags/<nation>.png` (committed), their `CREDITS.md`, and `build/flags/sheet.png` to look them over; Godot gives them their cloth (`ui/flag.gdshader`).
- A port city's surfaces (plaster, masonry, tiles, planks, brick, cobbles, earth, grass, paving) are made by `npm run city:build` into `godot/map/art/city/` (committed) from photographs `npm run city:download` fetches (`data/city/sources.json`, each credited in `godot/map/art/city/CREDITS.md`); the shaders count them in that file's order.
- The interface's art (vellum, gilded frames, leather, medallions, tiles, the astrolabe, the wind rose, the menu's painting and the boot splash) is drawn by `npm run ui:build` into `godot/ui/art/` (committed) from sources `npm run ui:download` fetches (`data/ui/sources.json`, each credited in `godot/ui/art/CREDITS.md`).
- `scripts/views.sh <dir>` takes the map's screenshots on the server's GPU (the views in `main.gd`'s `_bench`, selection included, in each map mode), for looking at the art; `godot --path godot -- --gpu` prints only the GPU's time in each mode; `scripts/views.sh`'s way with `-- --war <dir>` instead plays the AI at top speed until the Ottomans fight a war and shoots it. The game opens on its menu (New Game, Load, Settings, Credits); the tools (`--bench`, `--views`, `--gpu`, `--war`) skip it and play the Ottomans, and `-- --watch` watches the AI play every nation. F3 shows frame times. After adding a `class_name` script, run `godot --headless --path godot --import` once, or the game won't parse.
- `scripts/check.sh` runs every check: rustfmt, clippy with warnings as errors, `cargo test` (the golden hash, saves and replays, content up to date, the map numbered as the sim), the pipeline's types and tests, Godot's bench on the GPU, and the Linux and Android exports. `--quick` stops after the pipeline. Rust is in `~/.cargo/bin`, which a non-interactive shell may not have on its PATH.
- Commit at the end of each step with every check green, using Conventional Commits (`feat(sim): ...`, `fix(map): ...`).
