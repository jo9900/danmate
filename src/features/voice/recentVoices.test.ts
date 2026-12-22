import { describe, expect, it } from "vitest";
import { MAX_RECENT_VOICES, forgetVoice, rememberVoice, sanitizeRecentVoices } from "./recentVoices";

describe("recent voices", () => {
  it("puts the newest id first and keeps each id once", () => {
    expect(rememberVoice(["a", "b"], "c")).toEqual(["c", "a", "b"]);
    expect(rememberVoice(["a", "b", "c"], " b ")).toEqual(["b", "a", "c"]);
  });

  it("ignores a blank id", () => {
    expect(rememberVoice(["a"], "  ")).toEqual(["a"]);
  });

  it("keeps only the newest ten", () => {
    const many = Array.from({ length: MAX_RECENT_VOICES }, (_, index) => `voice-${index}`);
    const next = rememberVoice(many, "new");
    expect(next).toHaveLength(MAX_RECENT_VOICES);
    expect(next[0]).toBe("new");
    expect(next).not.toContain(`voice-${MAX_RECENT_VOICES - 1}`);
  });

  it("removes one id", () => {
    expect(forgetVoice(["a", "b"], "a")).toEqual(["b"]);
  });

  it("drops stored values that are not usable ids", () => {
    expect(sanitizeRecentVoices(["a", 3, "", "a", null, "b"])).toEqual(["a", "b"]);
    expect(sanitizeRecentVoices("a")).toEqual([]);
  });
});
