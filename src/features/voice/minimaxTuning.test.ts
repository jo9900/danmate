import { describe, expect, it } from "vitest";
import { DEFAULT_TUNING, emotionFor, isTuned, voiceModifyOf } from "./minimaxTuning";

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
});
