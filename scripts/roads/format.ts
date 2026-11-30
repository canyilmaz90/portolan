// The roads of 1490, as `npm run roads:build` writes them for the map pipeline: `godot/data/map/roads.bin.zst`.
//
// Itiner-e's lines, grouped by their own name, rank and certainty, in the map's pixels (Miller cylindrical,
// 8192 x 4096, as scripts/map/export.ts), simplified to a quarter of a map pixel and stored at an eighth of a pixel.
// Each road is one group of parts (a MultiLineString): the source splits a road into stretches where it crosses a
// map's edge or a source changes, and they are kept together under the road's name. The courses the source lacks
// (the gaps on named roads, and the medieval routes that are not Roman) are drawn by hand over the terrain and
// carry the certainty `hand` (scripts/roads/hand.ts).
//
// Layout (little-endian):
//   "RD49"                           magic
//   u8                               version (2)
//   u8                               named road count (at most 64)
//   u32                              string count, then each: u16 length, UTF-8 bytes
//   u32                              road count
//   u16 * named road count           string index of each named road (the order of data/map/roads-1490.json)
//   roads:
//     u16                            string index of the road's name
//     u8                             kind: 0 main, 1 secondary
//     u8                             certainty: 0 certain, 1 conjectured, 2 hypothetical, 3 hand
//     u64                            named road mask: bit i set when the road is part of named road i
//     u16                            part count
//     parts: u16 point count, then each point: u16 x, u16 y (eighths of a map pixel)

export const MAGIC = "RD49";
export const VERSION = 2;
export const STEPS = 8;
export const NAMED_LIMIT = 64;

export type Kind = "main" | "secondary";
export type Certainty = "certain" | "conjectured" | "hypothetical" | "hand";

export interface Road {
  /** Itiner-e's name, the two ends of the stretch ("Ariminum-Placentia"), or the hand course's label. */
  name: string;
  kind: Kind;
  certainty: Certainty;
  /** Bit i: part of named road i in `Roads.named`. */
  named: bigint;
  /** Its parts in map pixels. */
  parts: [number, number][][];
}

export interface Roads {
  /** The great roads of 1490 kept by hand (data/map/roads-1490.json), in its order. */
  named: string[];
  roads: Road[];
}

const KINDS: Kind[] = ["main", "secondary"];
const CERTAINTIES: Certainty[] = ["certain", "conjectured", "hypothetical", "hand"];

/** Whether `mask` has bit `i` (the `i`th named road). */
export const namedHas = (mask: bigint, i: number): boolean => ((mask >> BigInt(i)) & 1n) === 1n;
/** `mask` with bit `i` set. */
export const namedSet = (mask: bigint, i: number): bigint => mask | (1n << BigInt(i));

class Writer {
  private buf = Buffer.alloc(1 << 16);
  private at = 0;
  private need(n: number): void {
    if (this.at + n <= this.buf.length) return;
    let size = this.buf.length;
    while (size < this.at + n) size *= 2;
    const next = Buffer.alloc(size);
    this.buf.copy(next, 0, 0, this.at);
    this.buf = next;
  }
  u8(v: number): void {
    this.need(1);
    this.buf.writeUInt8(v & 0xff, this.at++);
  }
  u16(v: number): void {
    this.need(2);
    this.buf.writeUInt16LE(v, this.at);
    this.at += 2;
  }
  u32(v: number): void {
    this.need(4);
    this.buf.writeUInt32LE(v >>> 0, this.at);
    this.at += 4;
  }
  u64(v: bigint): void {
    this.need(8);
    this.buf.writeBigUInt64LE(BigInt.asUintN(64, v), this.at);
    this.at += 8;
  }
  bytes(b: Buffer): void {
    this.need(b.length);
    b.copy(this.buf, this.at);
    this.at += b.length;
  }
  done(): Buffer {
    return this.buf.subarray(0, this.at);
  }
}

class Reader {
  private at = 0;
  private readonly buf: Buffer;
  constructor(buf: Buffer) {
    this.buf = buf;
  }
  u8(): number {
    const v = this.buf.readUInt8(this.at);
    this.at += 1;
    return v;
  }
  u16(): number {
    const v = this.buf.readUInt16LE(this.at);
    this.at += 2;
    return v;
  }
  u32(): number {
    const v = this.buf.readUInt32LE(this.at);
    this.at += 4;
    return v;
  }
  u64(): bigint {
    const v = this.buf.readBigUInt64LE(this.at);
    this.at += 8;
    return v;
  }
  bytes(n: number): Buffer {
    const v = this.buf.subarray(this.at, this.at + n);
    this.at += n;
    return v;
  }
  get offset(): number {
    return this.at;
  }
}

const quantize = (v: number): number => Math.max(0, Math.min(65535, Math.round(v * STEPS)));

export function encode(roads: Roads): Buffer {
  if (roads.named.length > NAMED_LIMIT) throw new Error(`${roads.named.length} named roads: at most ${NAMED_LIMIT}`);
  const strings: string[] = [];
  const index = new Map<string, number>();
  const intern = (s: string): number => {
    let i = index.get(s);
    if (i === undefined) {
      i = strings.length;
      strings.push(s);
      index.set(s, i);
    }
    return i;
  };
  const names = roads.roads.map((r) => intern(r.name));
  const named = roads.named.map(intern);
  const w = new Writer();
  w.bytes(Buffer.from(MAGIC, "ascii"));
  w.u8(VERSION);
  w.u8(roads.named.length);
  w.u32(strings.length);
  for (const s of strings) {
    const b = Buffer.from(s, "utf8");
    if (b.length > 65535) throw new Error(`a name of ${b.length} bytes is too long`);
    w.u16(b.length);
    w.bytes(b);
  }
  w.u32(roads.roads.length);
  for (const i of named) w.u16(i);
  for (let r = 0; r < roads.roads.length; r++) {
    const road = roads.roads[r]!;
    w.u16(names[r]!);
    w.u8(KINDS.indexOf(road.kind));
    w.u8(CERTAINTIES.indexOf(road.certainty));
    w.u64(road.named);
    if (road.parts.length > 65535) throw new Error(`${road.name}: too many parts`);
    w.u16(road.parts.length);
    for (const part of road.parts) {
      if (part.length > 65535) throw new Error(`${road.name}: a part of ${part.length} points is too long`);
      w.u16(part.length);
      for (const [x, y] of part) {
        w.u16(quantize(x));
        w.u16(quantize(y));
      }
    }
  }
  return w.done();
}

export function decode(buf: Buffer): Roads {
  const r = new Reader(buf);
  const magic = r.bytes(4).toString("ascii");
  if (magic !== MAGIC) throw new Error(`not a roads file: ${magic}`);
  const version = r.u8();
  if (version !== VERSION) throw new Error(`roads format ${version}, this reader knows ${VERSION}`);
  const namedCount = r.u8();
  if (namedCount > NAMED_LIMIT) throw new Error(`${namedCount} named roads: at most ${NAMED_LIMIT}`);
  const stringCount = r.u32();
  const strings: string[] = [];
  for (let i = 0; i < stringCount; i++) strings.push(r.bytes(r.u16()).toString("utf8"));
  const roadCount = r.u32();
  const named = Array.from({ length: namedCount }, () => strings[r.u16()]!);
  const roads: Road[] = [];
  for (let i = 0; i < roadCount; i++) {
    const name = strings[r.u16()]!;
    const kind = KINDS[r.u8()];
    const certainty = CERTAINTIES[r.u8()];
    if (!kind || !certainty) throw new Error(`${name}: unknown kind or certainty`);
    const mask = r.u64();
    const partCount = r.u16();
    const parts: [number, number][][] = [];
    for (let p = 0; p < partCount; p++) {
      const points: [number, number][] = [];
      const n = r.u16();
      for (let k = 0; k < n; k++) points.push([r.u16() / STEPS, r.u16() / STEPS]);
      parts.push(points);
    }
    roads.push({ name, kind, certainty, named: mask, parts });
  }
  if (r.offset !== buf.length) throw new Error(`roads file has ${buf.length - r.offset} bytes left over`);
  return { named, roads };
}
