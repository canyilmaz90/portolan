// The places file Godot and the bridge read, godot/data/map/places.bin (zstd: places.bin.zst), written by
// scripts/places/build.ts. Little-endian throughout, every record aligned to four bytes:
//
//   header   "PLC1" (4 bytes), version u32 (2), county count u32, place count u32, names' byte length u32
//   counties per county, by county number: number u16 (as the county image and counties.json number it), 0 u16,
//            the seat's people in 1490 u32, its first place's index u32, its place count u32       (16 bytes each)
//   places   per place, a county's together, its towns first by rank, then its villages:
//            x f32, y f32 (map pixels, Miller, as the county image), people in 1490 u32, county u16, kind u8
//            (1 town, 2 village), evidence u8 (EVIDENCE bits), its name's offset u32 and length u16 in the names
//            (UTF-8; a village's is empty), walls u8 (0 open, 1 simple circuit, 2 towers & gates, 3 rocca/citadel,
//            255 none found yet / not surveyed), 0 u8                                                 (24 bytes each)
//   names    the towns' names in their form of 1490, UTF-8, one after another
//
// The seats themselves are not places here: each stands where content has it (the county's seat), with the people
// this file gives it.

export const MAGIC = "PLC1";
export const VERSION = 2;
export const TOWN = 1;
export const VILLAGE = 2;
/** Sentinel for `FilePlace.walls` when no 1490 fortification evidence has been found (or not surveyed, e.g. villages). */
export const WALLS_UNKNOWN = 255;

/** What a place's rank rests on, as bits. */
export const EVIDENCE = {
  /** Buringh's European urban population gives it people in 1500. */
  buringh: 1,
  /** A bishop's see in 1490 (Eubel, Hierarchia catholica II). */
  see: 2,
  /** A decision in data/places/places-1490.json (rank or people, with its source). */
  hand: 4,
  /** A commune's seat today (GeoNames), the comune or village centre the place grew from. */
  commune: 8,
  /** Placed by hand or by Buringh, where GeoNames has no place. */
  placed: 16,
  /** Moved a little off the water, a river or a slope onto land the place can stand on. */
  moved: 32,
} as const;

export interface FilePlace {
  x: number;
  y: number;
  pop: number;
  county: number;
  kind: typeof TOWN | typeof VILLAGE;
  evidence: number;
  /** Fortifications standing in 1490: 0 open, 1 simple circuit, 2 towers & gates, 3 rocca/citadel, 255 none found yet. */
  walls: number;
  name: string;
}

export interface FileCounty {
  number: number;
  seatPop: number;
  places: FilePlace[];
}

export function encode(counties: FileCounty[]): Buffer {
  const names: Buffer[] = [];
  let namesLength = 0;
  const places = counties.flatMap((c) => c.places);
  const buf = Buffer.alloc(20 + 16 * counties.length + 24 * places.length);
  buf.write(MAGIC, 0, "latin1");
  buf.writeUInt32LE(VERSION, 4);
  buf.writeUInt32LE(counties.length, 8);
  buf.writeUInt32LE(places.length, 12);
  let at = 20;
  let first = 0;
  for (const c of counties) {
    buf.writeUInt16LE(c.number, at);
    buf.writeUInt16LE(0, at + 2);
    buf.writeUInt32LE(c.seatPop, at + 4);
    buf.writeUInt32LE(first, at + 8);
    buf.writeUInt32LE(c.places.length, at + 12);
    first += c.places.length;
    at += 16;
  }
  for (const p of places) {
    const name = Buffer.from(p.name, "utf8");
    buf.writeFloatLE(p.x, at);
    buf.writeFloatLE(p.y, at + 4);
    buf.writeUInt32LE(p.pop, at + 8);
    buf.writeUInt16LE(p.county, at + 12);
    buf.writeUInt8(p.kind, at + 14);
    buf.writeUInt8(p.evidence, at + 15);
    buf.writeUInt32LE(namesLength, at + 16);
    buf.writeUInt16LE(name.length, at + 20);
    buf.writeUInt8(p.walls, at + 22);
    buf.writeUInt8(0, at + 23);
    names.push(name);
    namesLength += name.length;
    at += 24;
  }
  buf.writeUInt32LE(namesLength, 16);
  return Buffer.concat([buf, ...names]);
}

export function decode(buf: Buffer): FileCounty[] {
  if (buf.toString("latin1", 0, 4) !== MAGIC) throw new Error("not a places file");
  if (buf.readUInt32LE(4) !== VERSION) throw new Error(`places file version ${buf.readUInt32LE(4)}, expected ${VERSION}`);
  const countyCount = buf.readUInt32LE(8);
  const placeCount = buf.readUInt32LE(12);
  const namesAt = 20 + 16 * countyCount + 24 * placeCount;
  const places: FilePlace[] = [];
  for (let i = 0; i < placeCount; i++) {
    const at = 20 + 16 * countyCount + 24 * i;
    const offset = buf.readUInt32LE(at + 16);
    const length = buf.readUInt16LE(at + 20);
    places.push({
      x: buf.readFloatLE(at),
      y: buf.readFloatLE(at + 4),
      pop: buf.readUInt32LE(at + 8),
      county: buf.readUInt16LE(at + 12),
      kind: buf.readUInt8(at + 14) as typeof TOWN | typeof VILLAGE,
      evidence: buf.readUInt8(at + 15),
      walls: buf.readUInt8(at + 22),
      name: buf.toString("utf8", namesAt + offset, namesAt + offset + length),
    });
  }
  const counties: FileCounty[] = [];
  for (let k = 0; k < countyCount; k++) {
    const at = 20 + 16 * k;
    const first = buf.readUInt32LE(at + 8);
    const n = buf.readUInt32LE(at + 12);
    counties.push({ number: buf.readUInt16LE(at), seatPop: buf.readUInt32LE(at + 4), places: places.slice(first, first + n) });
  }
  return counties;
}
