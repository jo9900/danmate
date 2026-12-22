import { describe, expect, it } from "vitest";
import {
  MAX_NOTE_LENGTH,
  MAX_RECENT_VOICES,
  forgetVoice,
  noteVoice,
  rememberVoice,
  sanitizeRecentVoices,
  type RecentVoice,
} from "./recentVoices";

const plain = (...ids: string[]): RecentVoice[] => ids.map((id) => ({ id, note: "" }));
const idsOf = (voices: readonly RecentVoice[]) => voices.map((voice) => voice.id);

describe("recent voices", () => {
  it("puts the newest id first and keeps each id once", () => {
    expect(idsOf(rememberVoice(plain("a", "b"), "c"))).toEqual(["c", "a", "b"]);
    expect(idsOf(rememberVoice(plain("a", "b", "c"), " b "))).toEqual(["b", "a", "c"]);
  });

  it("keeps the note of an id that is used again", () => {
    const recent = [{ id: "a", note: "" }, { id: "b", note: "calm narrator" }];
    expect(rememberVoice(recent, "b")[0]).toEqual({ id: "b", note: "calm narrator" });
  });

  it("ignores a blank id", () => {
    expect(rememberVoice(plain("a"), "  ")).toEqual(plain("a"));
  });

  it("keeps only the newest ten", () => {
    const many = plain(...Array.from({ length: MAX_RECENT_VOICES }, (_, index) => `voice-${index}`));
    const next = rememberVoice(many, "new");
    expect(next).toHaveLength(MAX_RECENT_VOICES);
    expect(next[0].id).toBe("new");
    expect(idsOf(next)).not.toContain(`voice-${MAX_RECENT_VOICES - 1}`);
  });

  it("removes one id", () => {
    expect(forgetVoice(plain("a", "b"), "a")).toEqual(plain("b"));
  });

  it("sets, shortens and clears a note", () => {
    const noted = noteVoice(plain("a", "b"), "b", "  bright girl  ");
    expect(noted).toEqual([{ id: "a", note: "" }, { id: "b", note: "bright girl" }]);
    expect(noteVoice(noted, "b", "x".repeat(MAX_NOTE_LENGTH + 5))[1].note).toHaveLength(MAX_NOTE_LENGTH);
    expect(noteVoice(noted, "b", " ")[1].note).toBe("");
  });

  it("reads stored entries, including bare ids, and drops unusable ones", () => {
    const stored = ["a", 3, "", { id: "b", note: "soft" }, { id: "a", note: "again" }, { note: "no id" }, null];
    expect(sanitizeRecentVoices(stored)).toEqual([{ id: "a", note: "" }, { id: "b", note: "soft" }]);
    expect(sanitizeRecentVoices("a")).toEqual([]);
  });
});
