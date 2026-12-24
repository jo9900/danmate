import type { LiveEventKind } from "../../types/liveEvent";
import type { Pronunciation, VoiceModify } from "../../services/tts";
import type { ProviderConfig } from "./types";

/** "" lets MiniMax choose the emotion from the text. */
export const EMOTIONS = ["", "happy", "calm", "fluent", "surprised", "sad", "angry", "fearful", "disgusted"] as const;
/** "" applies no effect. */
export const SOUND_EFFECTS = ["", "spacious_echo", "auditorium_echo", "lofi_telephone", "robotic"] as const;

/** Emotions only some model series offer, by a marker in the model id. */
const SERIES_EMOTIONS: Record<string, readonly string[]> = { fluent: ["2.6", "2.8"] };
const DEFAULT_MODEL = "speech-2.8-turbo";

/** The emotions the given model can use; a blank model means the default one. */
export function emotionsFor(model: string): readonly string[] {
  const id = model.trim() || DEFAULT_MODEL;
  return EMOTIONS.filter((emotion) => SERIES_EMOTIONS[emotion]?.some((series) => id.includes(series)) ?? true);
}

/** The same limits the backend applies; an entry outside them would be skipped there. */
export const MAX_PRONUNCIATIONS = 50;
const MAX_WORD_LENGTH = 40;
const MAX_READING_LENGTH = 80;
const RULE_SEPARATOR = "/";

/** Why an entry cannot be added, as a key for the message; null when it is fine. */
export function pronunciationProblem(entry: Pronunciation, existingCount: number): string | null {
  if (entry.word === "" || entry.reading === "") return "empty";
  if (entry.word.includes(RULE_SEPARATOR) || entry.reading.includes(RULE_SEPARATOR)) return "separator";
  if (Array.from(entry.word).length > MAX_WORD_LENGTH || Array.from(entry.reading).length > MAX_READING_LENGTH) return "tooLong";
  if (existingCount >= MAX_PRONUNCIATIONS) return "tooMany";
  return null;
}

export const PITCH_RANGE = { min: -12, max: 12, step: 1 } as const;
export const MODIFY_RANGE = { min: -100, max: 100, step: 5 } as const;

/** The tuning fields of a provider config; every default leaves the voice as it was. */
export type TuningConfig = Pick<
  ProviderConfig,
  "emotion" | "cheerEmotion" | "pitch" | "modifyPitch" | "modifyIntensity" | "modifyTimbre" | "soundEffect"
>;

export const DEFAULT_TUNING: TuningConfig = {
  emotion: "",
  cheerEmotion: "",
  pitch: 0,
  modifyPitch: 0,
  modifyIntensity: 0,
  modifyTimbre: 0,
  soundEffect: "",
};

/** Lines that thank someone, which can have their own emotion. */
const CHEER_KINDS: readonly LiveEventKind[] = ["gift", "guard"];

export function isTuned(config: TuningConfig): boolean {
  return (Object.keys(DEFAULT_TUNING) as (keyof TuningConfig)[]).some((key) => config[key] !== DEFAULT_TUNING[key]);
}

/** The emotion for one line: thank-you lines use their own when one is chosen. */
export function emotionFor(config: TuningConfig, kind: LiveEventKind | undefined): string | undefined {
  const isCheer = kind !== undefined && CHEER_KINDS.includes(kind);
  const emotion = isCheer && config.cheerEmotion !== "" ? config.cheerEmotion : config.emotion;
  return emotion === "" ? undefined : emotion;
}

export function voiceModifyOf(config: TuningConfig): VoiceModify | undefined {
  const hasChange =
    config.modifyPitch !== 0 || config.modifyIntensity !== 0 || config.modifyTimbre !== 0 || config.soundEffect !== "";
  if (!hasChange) return undefined;
  return {
    pitch: config.modifyPitch,
    intensity: config.modifyIntensity,
    timbre: config.modifyTimbre,
    soundEffect: config.soundEffect === "" ? undefined : config.soundEffect,
  };
}
