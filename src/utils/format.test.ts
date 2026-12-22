import { describe, expect, it } from "vitest";
import { formatCount, formatElapsed } from "./format";

describe("formatting", () => {
  it("groups digits in counts", () => {
    expect(formatCount(0)).toBe("0");
    expect(formatCount(4812)).toBe("4,812");
    expect(formatCount(1234567)).toBe("1,234,567");
  });

  it("shows elapsed time as hours, minutes and seconds, past a day too", () => {
    expect(formatElapsed(0)).toBe("00:00:00");
    expect(formatElapsed((72 * 60 + 47) * 1000)).toBe("01:12:47");
    expect(formatElapsed(25 * 60 * 60 * 1000 + 5000)).toBe("25:00:05");
    expect(formatElapsed(-10)).toBe("00:00:00");
  });
});
