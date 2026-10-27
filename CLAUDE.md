# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Purpose

Portolan is a real-time-with-pause grand strategy game on the real world map: 1 January 1483 to world domination, with the look of EU5 or Total War's campaign map (no battles). It runs on Ubuntu first and Android later. Claude writes the code and explains key decisions; the user steers.

`docs/plan.md` is the action plan. The design (step 2) will live in `docs/design.md`; read it before any structural change once it exists, and update it when a structural decision changes.

## Where things come from

`/home/can/dev/learn-cc` is the archive this game grows from: its map pipeline (`scripts/map/`, `scripts/terrain/`), map data (`data/map/`), the 1483 nations and holders (`data/content/`), and `docs/lessons.md`, what we learnt there. Read the lessons before a structural decision. Port by copying and adapting; never depend on learn-cc at build time.

## Architecture rules (agreed so far)

- The simulation is a Rust library with no Godot in it: headless and deterministic (the same seed and the same orders always give the same game: seeded randomness only, integers in state, no wall clock), tested with `cargo test`. Godot reaches it through a thin bridge.
- Godot draws, takes input and shows the UI; every game rule lives in the sim.
- Tool versions are pinned: Godot 4.7.2 (`godot` on the PATH) and Rust stable via rustup.

## Workflow

- Commit at the end of each step with every check green, using Conventional Commits (`feat(sim): ...`, `fix(map): ...`).
