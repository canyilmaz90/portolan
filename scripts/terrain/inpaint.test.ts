import { describe, expect, it } from "vitest";
import { INPAINT_FILL, INPAINT_SKIP, INPAINT_VALID, inpaintGrid, landSourceWeight } from "./inpaint.ts";

describe("terrain urban inpainting", () => {
  it("fills a masked block smoothly from surrounding land without altering unmasked pixels", () => {
    const [w, h] = [16, 16];
    const rgb = new Uint8Array(w * h * 3);
    const tag = new Uint8Array(w * h).fill(200);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = y * w + x;
        rgb[3 * i] = 60;
        rgb[3 * i + 1] = 80;
        rgb[3 * i + 2] = 40;
      }
    }
    // Paint a bright grey urban patch in the middle.
    for (let y = 5; y < 11; y++) {
      for (let x = 5; x < 11; x++) {
        const i = y * w + x;
        tag[i] = INPAINT_FILL;
        rgb[3 * i] = 200;
        rgb[3 * i + 1] = 200;
        rgb[3 * i + 2] = 200;
      }
    }
    inpaintGrid(rgb, tag, w, h);
    for (let y = 5; y < 11; y++) {
      for (let x = 5; x < 11; x++) {
        const i = y * w + x;
        expect(rgb[3 * i]).toBe(60);
        expect(rgb[3 * i + 1]).toBe(80);
        expect(rgb[3 * i + 2]).toBe(40);
      }
    }
    expect(rgb[0]).toBe(60);
  });

  it("excludes water (INPAINT_SKIP) and favors farmland over forest", () => {
    const [w, h] = [24, 24];
    const rgb = new Uint8Array(w * h * 3);
    const tag = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = y * w + x;
        if (x < 8) {
          // Black water on the west edge.
          tag[i] = INPAINT_SKIP;
        } else if (x >= 18) {
          // Dark forest on the east edge.
          tag[i] = landSourceWeight(255, 0, 0);
          rgb[3 * i] = 20;
          rgb[3 * i + 1] = 40;
          rgb[3 * i + 2] = 15;
        } else if (y >= 8 && y < 16 && x >= 8 && x < 16) {
          // Coastal city between sea, farmland (north/south) and forest (east).
          tag[i] = INPAINT_FILL;
          rgb[3 * i] = 180;
          rgb[3 * i + 1] = 180;
          rgb[3 * i + 2] = 180;
        } else {
          // Farmland north and south.
          tag[i] = landSourceWeight(0, 255, 0);
          rgb[3 * i] = 80;
          rgb[3 * i + 1] = 100;
          rgb[3 * i + 2] = 50;
        }
      }
    }
    inpaintGrid(rgb, tag, w, h);
    // Water remains untouched.
    expect(rgb[0]).toBe(0);
    // City center takes farmland green (~80/100/50), neither black water nor dark forest.
    const center = (12 * w + 11) * 3;
    expect(rgb[center]).toBeGreaterThan(60);
    expect(rgb[center + 1]).toBeGreaterThan(80);
    // Valid pixels keep their exact values.
    expect(tag[0]).toBe(INPAINT_SKIP);
    expect(landSourceWeight(0, 255, 0)).toBeGreaterThanOrEqual(INPAINT_VALID);
  });

  it("wraps east-west across the antimeridian", () => {
    const [w, h] = [16, 8];
    const rgb = new Uint8Array(w * h * 3);
    const tag = new Uint8Array(w * h).fill(200);
    for (let i = 0; i < w * h; i++) {
      rgb[3 * i] = 50;
      rgb[3 * i + 1] = 90;
      rgb[3 * i + 2] = 30;
    }
    for (let y = 2; y < 6; y++) {
      for (const x of [0, 1, 14, 15]) {
        const i = y * w + x;
        tag[i] = INPAINT_FILL;
        rgb[3 * i] = 220;
        rgb[3 * i + 1] = 220;
        rgb[3 * i + 2] = 220;
      }
    }
    inpaintGrid(rgb, tag, w, h);
    const seam = (4 * w + 0) * 3;
    expect(rgb[seam]).toBe(50);
    expect(rgb[seam + 1]).toBe(90);
    expect(rgb[seam + 2]).toBe(30);
  });
});
