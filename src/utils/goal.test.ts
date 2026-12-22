import { describe, expect, it } from "vitest";
import { currentFollowers, goalProgress, parseGoalTarget } from "./goal";

describe("goalProgress", () => {
  it("reports the share reached and what is left", () => {
    expect(goalProgress(4812, 5000)).toEqual({ ratio: 0.9624, remaining: 188, isReached: false });
  });

  it("stops at full once the target is passed", () => {
    expect(goalProgress(5200, 5000)).toEqual({ ratio: 1, remaining: 0, isReached: true });
  });

  it("treats a missing or negative count as zero", () => {
    expect(goalProgress(-5, 100)).toEqual({ ratio: 0, remaining: 100, isReached: false });
  });

  it("is empty for a target of zero", () => {
    expect(goalProgress(10, 0)).toEqual({ ratio: 0, remaining: 0, isReached: false });
  });
});

describe("currentFollowers", () => {
  it("adds only the follows seen after the count was fetched", () => {
    expect(currentFollowers(4789, 23, 0)).toBe(4812);
    expect(currentFollowers(4800, 23, 11)).toBe(4812);
  });

  it("does not go below the fetched count after the session counter resets", () => {
    expect(currentFollowers(4800, 0, 11)).toBe(4800);
  });
});

describe("parseGoalTarget", () => {
  it("accepts whole positive numbers, with separators", () => {
    expect(parseGoalTarget("5000")).toBe(5000);
    expect(parseGoalTarget(" 5,000 ")).toBe(5000);
  });

  it("rejects everything else", () => {
    for (const text of ["", "0", "-5", "12.5", "abc", "1e3", "999999999999"]) {
      expect(parseGoalTarget(text)).toBeNull();
    }
  });
});
