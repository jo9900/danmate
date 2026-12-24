import { describe, expect, it } from "vitest";
import {
  DEFAULT_TUNING,
  MAX_PRONUNCIATIONS,
  emotionFor,
  emotionsFor,
  isTuned,
  pronunciationProblem,
  voiceModifyOf,
} from "./minimaxTuning";

describe("MiniMax tuning", () => {
  it("sends nothing extra with the defaults", () => {
    expect(isTuned(DEFAULT_TUNING)).toBe(false);
    expect(emotionFor(DEFAULT_TUNING, "chat")).toBeUndefined();
    expect(emotionFor(DEFAULT_TUNING, "gift")).toBeUndefined();
    expect(voiceModifyOf(DEFAULT_TUNING)).toBeUndefined();
  });

  it("uses the thank-you emotion for gifts and guard purchases only", () => {
    const config = { ...DEFAULT_TUNING, emotion: "calm", cheerEmotion: "happy" };
    expect(emotionFor(config, "chat")).toBe("calm");
    expect(emotionFor(config, "superChat")).toBe("calm");
    expect(emotionFor(config, "gift")).toBe("happy");
    expect(emotionFor(config, "guard")).toBe("happy");
    expect(emotionFor(config, undefined)).toBe("calm");
  });

  it("falls back to the general emotion when no thank-you emotion is chosen", () => {
    expect(emotionFor({ ...DEFAULT_TUNING, emotion: "sad" }, "gift")).toBe("sad");
  });

  it("builds the voice colouring only from what was changed", () => {
    expect(voiceModifyOf({ ...DEFAULT_TUNING, modifyTimbre: 30 })).toEqual({
      pitch: 0,
      intensity: 0,
      timbre: 30,
      soundEffect: undefined,
    });
    expect(voiceModifyOf({ ...DEFAULT_TUNING, soundEffect: "robotic" })?.soundEffect).toBe("robotic");
  });

  it("offers the fluent emotion only for the model series that have it", () => {
    expect(emotionsFor("speech-2.8-turbo")).toContain("fluent");
    expect(emotionsFor("")).toContain("fluent");
    expect(emotionsFor("speech-02-hd")).not.toContain("fluent");
    expect(emotionsFor("speech-02-hd")).toContain("happy");
  });

  it("explains why a dictionary entry cannot be added", () => {
    expect(pronunciationProblem({ word: "awsl", reading: "a wo si le" }, 0)).toBeNull();
    expect(pronunciationProblem({ word: "", reading: "x" }, 0)).toBe("empty");
    expect(pronunciationProblem({ word: "a/b", reading: "x" }, 0)).toBe("separator");
    expect(pronunciationProblem({ word: "w".repeat(41), reading: "x" }, 0)).toBe("tooLong");
    expect(pronunciationProblem({ word: "w", reading: "x" }, MAX_PRONUNCIATIONS)).toBe("tooMany");
  });
});
