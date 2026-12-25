import { describe, expect, it } from "vitest";
import type { Caption } from "../services/broadcast";
import { fitPlace, holdText, movePlace, resizePlace, snapMove, snapResize, WHOLE } from "./placement";

const RANGE = { x: 0.01, y: 0.01 };
const PLACE = { x: 0.4, y: 0.4, width: 0.2, height: 0.2 };
const caption = (alignment: Caption["alignment"]): Caption => ({
  text: "a",
  fontSize: 50,
  color: [255, 255, 255],
  isBold: false,
  hasBacking: false,
  alignment,
});

describe("areas", () => {
  it("take the shape of what they show", () => {
    expect(fitPlace(WHOLE, { width: 2560, height: 1440 })).toEqual(WHOLE);
    expect(fitPlace(WHOLE, { width: 1024, height: 768 })).toMatchObject({ x: 0.125, width: 0.75 });
  });

  it("hold a text on the side it is aligned to", () => {
    const size = { width: 960, height: 200 };
    const place = { x: 0.4, y: 0.5, width: 0.2, height: 0.1 };
    expect(holdText(place, caption("left"), size)).toMatchObject({ x: 0.4, width: 0.25 });
    const right = holdText(place, caption("right"), size);
    expect(right.x + right.width).toBeCloseTo(0.6);
    expect(holdText(place, caption("left"), { width: 9600, height: 200 })).toMatchObject({ x: 0, width: 1 });
  });

  it("stay inside the picture", () => {
    expect(movePlace(PLACE, 1, -1)).toMatchObject({ x: 0.8, y: 0 });
    const large = resizePlace(PLACE, "se", 5, 5, false);
    expect(large.x + large.width).toBeCloseTo(1);
    expect(resizePlace(PLACE, "nw", 5, 5, false).width).toBeGreaterThan(0);
  });

  it("keep the opposite corner and the shape while resizing", () => {
    const next = resizePlace({ x: 0.4, y: 0.4, width: 0.2, height: 0.1 }, "nw", -0.1, 0, true);
    expect(next.x + next.width).toBeCloseTo(0.6);
    expect(next.y + next.height).toBeCloseTo(0.5);
    expect(next.width / next.height).toBeCloseTo(2);
    const most = resizePlace({ x: 0.4, y: 0.4, width: 0.2, height: 0.1 }, "se", 9, 9, true);
    expect(most.width / most.height).toBeCloseTo(2);
    expect(most.x + most.width).toBeCloseTo(1);
  });
});

describe("snapping", () => {
  it("meets the edges and the middle of the picture", () => {
    expect(snapMove({ ...PLACE, x: 0.006 }, [], RANGE)).toMatchObject({ place: { x: 0 }, guides: { x: 0, y: 0.5 } });
    expect(snapMove({ ...PLACE, x: 0.1, y: 0.1 }, [], RANGE).guides).toEqual({ x: null, y: null });
  });

  it("meets other areas", () => {
    const { place, guides } = snapMove({ ...PLACE, x: 0.705, y: 0.1 }, [{ x: 0.1, y: 0.7, width: 0.6, height: 0.2 }], RANGE);
    expect(place.x).toBeCloseTo(0.7);
    expect(guides.x).toBeCloseTo(0.7);
  });

  it("only moves the dragged sides", () => {
    const { place } = snapResize({ x: 0.3, y: 0.3, width: 0.695, height: 0.2 }, "se", [], RANGE, false);
    expect(place.x).toBe(0.3);
    expect(place.x + place.width).toBeCloseTo(1);
  });
});
