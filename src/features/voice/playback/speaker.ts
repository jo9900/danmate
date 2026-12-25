import { writeLog } from "../../../services/logs";
import { synthesizeSpeech, toTtsError, type TextSegment, type TtsRequest } from "../../../services/tts";
import type { LiveEventKind } from "../../../types/liveEvent";
import type { SpeakHandle, SpeakOutcome } from "../engine/voiceEngine";
import { emotionFor, voiceModifyOf } from "../minimaxTuning";
import { SYSTEM_PROVIDER, type ProviderConfig, type ProviderId } from "../types";
import { speakWithSystemVoice, type SystemSpeakRequest } from "./systemVoice";

export interface SpeakRequest {
  text: string;
  provider: ProviderId;
  config: ProviderConfig;
  /** Voice and speed used when the system voice reads the line. */
  systemConfig: ProviderConfig;
  /** 0–100 */
  volume: number;
  language: string;
  /** Read the line with the system voice when the provider fails. */
  fallBackToSystem: boolean;
  /** What the line is about; absent for a preview. */
  kind?: LiveEventKind;
  /** `text` in parts, so the provider can honour pauses and sounds in the streamer's sentence only. */
  segments?: readonly TextSegment[];
}

const LOG_SCOPE = "voice";
const AUDIO_TYPE = "audio/mpeg";
const PLAYBACK_ERROR = "playback";

const optional = (value: string) => value.trim() || undefined;

function toTtsRequest(request: SpeakRequest, provider: TtsRequest["provider"]): TtsRequest {
  const { config } = request;
  return {
    provider,
    text: request.text,
    voice: config.voice.trim(),
    speed: config.speed,
    model: optional(config.model),
    site: provider === "minimax" ? config.site : undefined,
    groupId: provider === "minimax" ? optional(config.groupId) : undefined,
    region: provider === "azure" ? optional(config.region) : undefined,
    baseUrl: provider === "openai" ? optional(config.baseUrl) : undefined,
    emotion: provider === "minimax" ? emotionFor(config, request.kind) : undefined,
    pitch: provider === "minimax" && config.pitch !== 0 ? config.pitch : undefined,
    voiceModify: provider === "minimax" ? voiceModifyOf(config) : undefined,
    segments: request.segments,
    pronunciations: provider === "minimax" && config.pronunciations.length > 0 ? config.pronunciations : undefined,
  };
}

interface Playback {
  audio: HTMLAudioElement;
  /** Stops playback and settles `done`; needed because a paused element never fires `ended`. */
  stop(): void;
}

function playAudio(bytes: ArrayBuffer, volume: number, onReady: (playback: Playback) => void): Promise<void> {
  const url = URL.createObjectURL(new Blob([bytes], { type: AUDIO_TYPE }));
  const audio = new Audio(url);
  audio.volume = volume / 100;
  return new Promise<void>((resolve, reject) => {
    audio.onended = () => resolve();
    audio.onerror = () => reject(new Error(PLAYBACK_ERROR));
    const stop = () => {
      audio.pause();
      resolve();
    };
    onReady({ audio, stop });
  }).finally(() => URL.revokeObjectURL(url));
}

/**
 * Plays one line at a time. Volume changes reach the line that is playing.
 */
export function createSpeaker() {
  let volume = 100;
  let liveAudio: HTMLAudioElement | null = null;

  function speakWithProvider(request: SpeakRequest, provider: TtsRequest["provider"]): SpeakHandle {
    let isCancelled = false;
    let isPaused = false;
    let audio: HTMLAudioElement | null = null;
    let stopAudio: () => void = () => undefined;
    let fallback: SpeakHandle | null = null;
    let settleCancelled: () => void = () => undefined;
    const cancelled = new Promise<SpeakOutcome>((resolve) => {
      settleCancelled = () => resolve({});
    });

    const systemRequest = (errorCode: string): SystemSpeakRequest => ({
      text: request.text,
      voice: request.systemConfig.voice,
      speed: request.systemConfig.speed,
      volume,
      language: request.language,
      startPaused: isPaused,
      errorCode,
    });

    async function run(): Promise<SpeakOutcome> {
      try {
        const bytes = await synthesizeSpeech(toTtsRequest(request, provider));
        if (isCancelled) return {};
        await playAudio(bytes, volume, (playback) => {
          const element = playback.audio;
          audio = element;
          stopAudio = playback.stop;
          liveAudio = element;
          if (!isPaused) void element.play().catch(() => element.onerror?.(new Event("error")));
        });
        return {};
      } catch (error) {
        if (isCancelled) return {};
        const isPlaybackError = error instanceof Error && error.message === PLAYBACK_ERROR;
        const { code, detail } = isPlaybackError ? { code: PLAYBACK_ERROR, detail: undefined } : toTtsError(error);
        // Only the provider and the code are logged, never the text being read.
        writeLog("warn", LOG_SCOPE, `${provider} failed: ${code}`);
        if (!request.fallBackToSystem) return { errorCode: code, errorDetail: detail };
        fallback = speakWithSystemVoice(systemRequest(code));
        return fallback.done;
      } finally {
        if (liveAudio === audio) liveAudio = null;
      }
    }

    return {
      done: Promise.race([run(), cancelled]),
      cancel() {
        isCancelled = true;
        stopAudio();
        fallback?.cancel();
        settleCancelled();
      },
      pause() {
        isPaused = true;
        audio?.pause();
        fallback?.pause();
      },
      resume() {
        isPaused = false;
        void audio?.play().catch(() => undefined);
        fallback?.resume();
      },
    };
  }

  return {
    setVolume(next: number): void {
      volume = next;
      if (liveAudio) liveAudio.volume = next / 100;
    },

    speak(request: SpeakRequest): SpeakHandle {
      volume = request.volume;
      if (request.provider !== SYSTEM_PROVIDER) return speakWithProvider(request, request.provider);
      return speakWithSystemVoice({
        text: request.text,
        voice: request.systemConfig.voice,
        speed: request.systemConfig.speed,
        volume,
        language: request.language,
        startPaused: false,
      });
    },
  };
}

export type Speaker = ReturnType<typeof createSpeaker>;
