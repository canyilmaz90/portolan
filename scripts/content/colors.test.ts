import { describe, expect, it } from "vitest";
import { APART, fromOklab, hexToRgb, oklab, separate, shown } from "./colors.ts";

const gap = (a: string, b: string) => {
  const [x, y] = [shown(a, false), shown(b, false)];
  return Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]);
};

describe("nations' colors", () => {
  it("round-trips OKLab", () => {
    const lin = hexToRgb("#2f7d5b");
    const back = fromOklab(oklab(lin));
    back.forEach((x, i) => expect(x).toBeCloseTo(lin[i] ?? NaN, 5));
  });

  it("moves the smaller of two look-alike neighbors, and leaves strangers alone", () => {
    const holders = [
      { id: "big", color: "#c8102e", subject: false, size: 40 },
      { id: "small", color: "#c41a33", subject: false, size: 3 },
      { id: "far", color: "#c8102e", subject: false, size: 2 },
    ];
    const changed = separate(holders, [["big", "small"]]);
    expect(Object.keys(changed)).toEqual(["small"]);
    expect(gap("#c8102e", changed.small ?? "#c8102e")).toBeGreaterThanOrEqual(APART);
  });
});
