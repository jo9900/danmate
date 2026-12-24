import { expect, it } from "vitest";
import { fromHexColor, toHexColor } from "./color";

it("turns colours into text and back", () => {
  expect(toHexColor([255, 107, 5])).toBe("#ff6b05");
  expect(fromHexColor("#ff6b05")).toEqual([255, 107, 5]);
});
