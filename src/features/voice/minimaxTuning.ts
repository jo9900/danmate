import type { LiveEventKind } from "../../types/liveEvent";
import type { VoiceModify } from "../../services/tts";
import type { ProviderConfig } from "./types";

/** "" lets MiniMax choose the emotion from the text. */
export const EMOTIONS = ["", "happy", "calm", "fluent", "surprised", "sad", "angry", "fearful", "disgusted"] as const;
/** "" applies no effect. */
export const SOUND_EFFECTS = ["", "spacious_echo", "auditorium_echo", "lofi_telephone", "robotic"] as const;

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
