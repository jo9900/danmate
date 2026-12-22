export const MAX_RECENT_VOICES = 10;

/** Puts a voice id at the front of the list, without duplicates, keeping the newest ten. */
export function rememberVoice(recent: readonly string[], voice: string): string[] {
  const id = voice.trim();
  if (id === "") return [...recent];
  return [id, ...recent.filter((known) => known !== id)].slice(0, MAX_RECENT_VOICES);
}

export function forgetVoice(recent: readonly string[], voice: string): string[] {
  return recent.filter((known) => known !== voice);
}

/** Reads a stored list defensively: anything that is not a non-empty string is dropped. */
export function sanitizeRecentVoices(stored: unknown): string[] {
  if (!Array.isArray(stored)) return [];
  const ids = stored.filter((item): item is string => typeof item === "string" && item.trim() !== "");
  return [...new Set(ids)].slice(0, MAX_RECENT_VOICES);
}
