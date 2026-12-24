import i18n from "../../i18n";
import type { TextSegment } from "../../services/tts";
import type { LiveEventKind } from "../../types/liveEvent";
import type { VoiceEngine } from "./engine/voiceEngine";
import { createSpeaker, type SpeakRequest } from "./playback/speaker";
import { SYSTEM_PROVIDER, type ProviderConfig, type ProviderId, type VoiceSettings } from "./types";

/** One speaker for the whole app, shared by the engine and the preview button. */
export const speaker = createSpeaker();

let engine: VoiceEngine | null = null;

export function setActiveEngine(next: VoiceEngine | null): void {
  engine = next;
}

export const voiceActions = {
  togglePause(): void {
    engine?.togglePause();
  },
  skip(): void {
    engine?.skip();
  },
};

interface SpeakRequestInput {
  text: string;
  provider: ProviderId;
  config: ProviderConfig;
  settings: VoiceSettings;
  fallBackToSystem: boolean;
  kind?: LiveEventKind;
  segments?: readonly TextSegment[];
}

export function buildSpeakRequest(input: SpeakRequestInput): SpeakRequest {
  const { settings, provider, config } = input;
  return {
    text: input.text,
    provider,
    config,
    systemConfig: provider === SYSTEM_PROVIDER ? config : settings.providers[SYSTEM_PROVIDER],
    volume: settings.volume,
    language: i18n.language,
    fallBackToSystem: input.fallBackToSystem,
    kind: input.kind,
    segments: input.segments,
  };
}
