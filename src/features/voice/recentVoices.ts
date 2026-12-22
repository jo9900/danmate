export const MAX_RECENT_VOICES = 10;
export const MAX_NOTE_LENGTH = 40;

/** A voice id that worked before, with the user's own name for it. */
export interface RecentVoice {
  id: string;
  /** Empty when the user gave it no name. */
  note: string;
}

/** Puts a voice id at the front of the list, keeping its note, without duplicates and at most ten. */
export function rememberVoice(recent: readonly RecentVoice[], voice: string): RecentVoice[] {
  const id = voice.trim();
  if (id === "") return [...recent];
  const note = recent.find((known) => known.id === id)?.note ?? "";
  return [{ id, note }, ...recent.filter((known) => known.id !== id)].slice(0, MAX_RECENT_VOICES);
}

export function forgetVoice(recent: readonly RecentVoice[], id: string): RecentVoice[] {
  return recent.filter((known) => known.id !== id);
}

export function noteVoice(recent: readonly RecentVoice[], id: string, note: string): RecentVoice[] {
  const trimmed = note.trim().slice(0, MAX_NOTE_LENGTH);
  return recent.map((known) => (known.id === id ? { ...known, note: trimmed } : known));
}

function toRecentVoice(item: unknown): RecentVoice | null {
  if (typeof item === "string") return item.trim() === "" ? null : { id: item.trim(), note: "" };
  if (typeof item !== "object" || item === null) return null;
  const { id, note } = item as { id?: unknown; note?: unknown };
  if (typeof id !== "string" || id.trim() === "") return null;
  return { id: id.trim(), note: typeof note === "string" ? note.slice(0, MAX_NOTE_LENGTH) : "" };
}

/** Reads a stored list defensively: entries without a usable id are dropped. */
export function sanitizeRecentVoices(stored: unknown): RecentVoice[] {
  if (!Array.isArray(stored)) return [];
  const seen = new Set<string>();
  const voices: RecentVoice[] = [];
  for (const item of stored) {
    const voice = toRecentVoice(item);
    if (!voice || seen.has(voice.id)) continue;
    seen.add(voice.id);
    voices.push(voice);
  }
  return voices.slice(0, MAX_RECENT_VOICES);
}
