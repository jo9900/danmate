// Bilibili sends built-in emotes as bracketed names, for example "[doge]".
const BRACKET_EMOTE = /\[[^[\]]{1,12}\]/g;
const SYMBOLS_ONLY = /^[\p{P}\p{S}\p{Z}\p{M}\p{Cf}\p{Extended_Pictographic}\s]*$/u;

export function isSymbolsOnly(text: string): boolean {
  return SYMBOLS_ONLY.test(text.replace(BRACKET_EMOTE, ""));
}

export function countCharacters(text: string): number {
  return Array.from(text).length;
}

const normalize = (text: string) => text.trim().toLowerCase();

export function containsBlockedWord(text: string, blockedWords: readonly string[]): boolean {
  const haystack = text.toLowerCase();
  return blockedWords.some((word) => {
    const needle = normalize(word);
    return needle !== "" && haystack.includes(needle);
  });
}

/** Entries match a user name (case-insensitive) or a UID. */
export function isMutedUser(user: string, uid: number, mutedUsers: readonly string[]): boolean {
  const name = normalize(user);
  const id = String(uid);
  return mutedUsers.some((entry) => {
    const muted = normalize(entry);
    return muted !== "" && (muted === name || muted === id);
  });
}
