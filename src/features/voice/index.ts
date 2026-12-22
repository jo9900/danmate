// Placeholder surface for the read-aloud feature. The real implementation
// replaces this file and keeps the same exports.

export function VoiceEngineHost(): null {
  return null;
}

export function VoiceQueuePanel(): null {
  return null;
}

export function VoiceVolumePanel(): null {
  return null;
}

export const voiceActions = {
  togglePause(): void {},
  skip(): void {},
};

export function useVoiceSummary(): { isPaused: boolean; charsRead: number; providerLabel: string } {
  return { isPaused: false, charsRead: 0, providerLabel: "" };
}
