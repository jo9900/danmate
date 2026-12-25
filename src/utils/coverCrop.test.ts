import { describe, expect, it } from "vitest";
import { CENTERED, cropRect, fitCrop, isTooSmall, MAX_ZOOM, panCrop } from "./coverCrop";

const WIDE = { width: 1920, height: 1080 };
const TALL = { width: 1080, height: 1920 };

describe("cover crop", () => {
  it("takes the largest centred 4:3 part by default", () => {
    expect(cropRect(WIDE, CENTERED)).toEqual({ x: 240, y: 0, width: 1440, height: 1080 });
    expect(cropRect(TALL, CENTERED)).toEqual({ x: 0, y: 555, width: 1080, height: 810 });
  });

  it("follows the drag: moving the picture right shows more of its left side", () => {
    expect(cropRect(WIDE, panCrop(WIDE, CENTERED, 0.1, 0)).x).toBeCloseTo(96);
  });

  it("never leaves the picture", () => {
    expect(cropRect(WIDE, panCrop(WIDE, CENTERED, 5, 5))).toMatchObject({ x: 0, y: 0 });
    const farRight = cropRect(WIDE, panCrop(WIDE, { ...CENTERED, zoom: 2 }, -5, -5));
    expect(farRight.x + farRight.width).toBeCloseTo(WIDE.width);
    expect(farRight.y + farRight.height).toBeCloseTo(WIDE.height);
  });

  it("pulls the part back inside when zooming out at an edge", () => {
    const atEdge = panCrop(WIDE, { ...CENTERED, zoom: 4 }, 9, 9);
    expect(cropRect(WIDE, fitCrop(WIDE, { ...atEdge, zoom: 1 }))).toMatchObject({ x: 0, y: 0 });
  });

  it("limits the zoom", () => {
    expect(fitCrop(WIDE, { ...CENTERED, zoom: 99 }).zoom).toBe(MAX_ZOOM);
    expect(fitCrop(WIDE, { ...CENTERED, zoom: 0 }).zoom).toBe(1);
  });

  it("warns once the part is smaller than the cover", () => {
    expect(isTooSmall(WIDE, { ...CENTERED, zoom: 2 })).toBe(false);
    expect(isTooSmall(WIDE, { ...CENTERED, zoom: 2.1 })).toBe(true);
    expect(isTooSmall({ width: 640, height: 480 }, CENTERED)).toBe(true);
  });
});
