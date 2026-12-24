import { invoke } from "@tauri-apps/api/core";

/** Services on the web, each used with the user's own key. */
export type KeyedProviderId = "minimax" | "azure" | "elevenlabs" | "openai";
/** Everything the backend can speak with; "melotts" runs on this computer and needs no key. */
export type TtsProviderId = KeyedProviderId | "melotts";
export type MinimaxSite = "cn" | "intl";

export interface TtsRequest {
  provider: TtsProviderId;
  text: string;
  voice: string;
  /** 1 is normal speed. */
  speed: number;
  model?: string;
  site?: MinimaxSite;
  groupId?: string;
  region?: string;
  baseUrl?: string;
  /** MiniMax only; absent lets the model choose. */
  emotion?: string;
  /** MiniMax only, -12 to 12. */
  pitch?: number;
  /** MiniMax only. */
  voiceModify?: VoiceModify;
  /** The line in parts; when present the backend builds the text from it. */
  segments?: readonly TextSegment[];
  /** MiniMax only: how to say certain words. */
  pronunciations?: readonly Pronunciation[];
}

/** `trusted` marks the streamer's own sentence; everything else came from a viewer. */
export interface TextSegment {
  text: string;
  trusted: boolean;
}

export interface Pronunciation {
  word: string;
  reading: string;
}

/** MiniMax voice colouring; each number runs from -100 to 100 and 0 changes nothing. */
export interface VoiceModify {
  pitch: number;
  intensity: number;
  timbre: number;
  soundEffect?: string;
}

export const TTS_ERROR_CODES = [
  "noKey",
  "authFailed",
  "quota",
  "rateLimited",
  "rejected",
  "notRunning",
  "tooSlow",
  "network",
  "unexpected",
] as const;
export type TtsErrorCode = (typeof TTS_ERROR_CODES)[number];

export interface TtsError {
  code: TtsErrorCode;
  detail?: string;
}

function isTtsErrorCode(value: unknown): value is TtsErrorCode {
  return TTS_ERROR_CODES.some((code) => code === value);
}

/** Turns whatever `invoke` rejected with into a stable error. */
export function toTtsError(error: unknown): TtsError {
  if (typeof error !== "object" || error === null) return { code: "unexpected" };
  const { code, detail } = error as { code?: unknown; detail?: unknown };
  if (!isTtsErrorCode(code)) return { code: "unexpected" };
  return typeof detail === "string" ? { code, detail } : { code };
}

/** Returns encoded audio (MP3). The API key is read from the keychain by the backend. */
export const synthesizeSpeech = (request: TtsRequest) => invoke<ArrayBuffer>("tts_synthesize", { request });
