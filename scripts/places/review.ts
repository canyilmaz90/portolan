// The hand review's view of the places (build/places/places.json, from npm run places:build): each county's seat,
// its towns with the evidence for their rank, and the best candidates passed over and why, to set against the
// sources and fix in data/places/places-1490.json.
//
//   npm run places:review [-- <county id> ...]

import { readFileSync } from "node:fs";
import type { CountyReview } from "./build.ts";
import { REVIEW } from "./build.ts";

const { counties, warnings } = JSON.parse(readFileSync(REVIEW, "utf8")) as { counties: CountyReview[]; warnings: string[] };
const only = process.argv.slice(2);
for (const c of counties) {
  if (only.length > 0 && !only.includes(c.id)) continue;
  console.log(
    `\n== ${c.id} (${c.name}), ${c.terrain}: ${c.pop} people on ${c.areaKm2} km² (${c.openKm2} settled); seat ${c.seatPop} (${c.seatSource}); ` +
      `towns ${c.towns.length}/${c.want.towns}, villages ${c.villages.length}/${c.want.villages}`,
  );
  for (const t of c.towns) console.log(`   T ${t.name} ${t.pop}  [${t.why}]`);
  for (const p of c.passed) console.log(`   - ${p.name} (${p.rank}, ${p.why})  [${p.evidence}]`);
  const dropped = Object.entries(c.dropped).map(([k, v]) => `${k} ${v}`).join(", ");
  if (dropped) console.log(`   left out: ${dropped}`);
}
for (const w of warnings) console.log(`warning: ${w}`);
