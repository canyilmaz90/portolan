// Writes the game-icons.net symbols that content names (resources', buildings', units' and faiths' icons) and those the
// interface uses (UI below) as white SVGs into godot/ui/icons/, for Godot to tint. game-icons.net is CC BY 3.0: its
// credit is in godot/ui/icons/LICENSE.md.
// Usage: npm run content:icons

import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "../..");
const set = JSON.parse(readFileSync(join(root, "node_modules/@iconify-json/game-icons/icons.json"), "utf8")) as {
  icons: Record<string, { body: string }>;
  aliases?: Record<string, { parent: string }>;
  width: number;
  height: number;
};
/** The interface's own symbols (godot/ui/hud.gd): money, men, land, building, the map's modes, diplomacy, time. */
const UI = [
  "anchor", "anvil", "backup", "bank", "broken-shield", "camping-tent", "cancel", "castle", "checked-shield", "cog",
  "coins", "compass", "crossed-swords", "crown", "dove", "family-house", "fast-backward-button",
  "fast-forward-button", "flying-flag", "guards", "hammer-nails", "hand", "hourglass", "knight-banner", "load",
  "mountains", "pause-button", "pay-money", "person", "play-button", "prayer", "rally-the-troops", "receive-money",
  "sands-of-time", "scales", "shaking-hands", "shield", "split-arrows", "stone-tower", "stone-wall", "sword-clash",
  "tired-eye", "trash-can", "two-coins", "village", "walking-boot", "wheat",
];
const content = join(root, "data/content");
const names = new Set<string>(UI);
for (const file of ["resources.json", "buildings.json", "units.json", "religions.json"]) {
  for (const item of JSON.parse(readFileSync(join(content, file), "utf8")) as { icon?: string }[]) {
    if (item.icon) names.add(item.icon);
  }
}
const out = join(root, "godot/ui/icons");
mkdirSync(out, { recursive: true });
// Symbols no longer named go, with their import files.
for (const file of readdirSync(out)) {
  const name = file.replace(/\.svg(\.import)?$/, "");
  if (file.endsWith(".svg") || file.endsWith(".svg.import")) if (!names.has(name)) rmSync(join(out, file));
}
const missing: string[] = [];
for (const name of [...names].sort()) {
  const icon = set.icons[name] ?? set.icons[set.aliases?.[name]?.parent ?? ""];
  if (!icon) {
    missing.push(name);
    continue;
  }
  const body = icon.body.replaceAll("currentColor", "#ffffff");
  writeFileSync(
    join(out, `${name}.svg`),
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${set.width} ${set.height}" width="64" height="64">${body}</svg>\n`,
  );
}
writeFileSync(
  join(out, "LICENSE.md"),
  "These symbols are from game-icons.net (https://game-icons.net), by Lorc, Delapouite and the site's other\n" +
    "contributors, under CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/). Written by\n" +
    "scripts/content/icons.ts from @iconify-json/game-icons; never edited by hand.\n",
);
if (missing.length) throw new Error(`not in game-icons.net: ${missing.join(", ")}`);
console.log(`wrote ${names.size} icons to godot/ui/icons/`);
