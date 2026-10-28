import { describe, expect, it } from "vitest";
import { MinHeap } from "./heap.ts";

describe("MinHeap", () => {
  it("pops in order", () => {
    const heap = new MinHeap<number>((a, b) => a - b);
    for (const n of [5, 1, 9, 3, 3, 7, 0]) heap.push(n);
    const out: number[] = [];
    for (let n = heap.pop(); n !== undefined; n = heap.pop()) out.push(n);
    expect(out).toEqual([0, 1, 3, 3, 5, 7, 9]);
  });
});
