/** Every error code a backend command in the contract can return. */
export const KNOWN_ERROR_CODES = [
  "network",
  "notLoggedIn",
  "loginExpired",
  "needFaceAuth",
  "areaNotAllowed",
  "rateLimited",
  "broadcastUnsupported",
  "noGraphics",
  "noEncoder",
  "badTarget",
  "notPrepared",
  "keychain",
  "unexpected",
] as const;

export type KnownErrorCode = (typeof KNOWN_ERROR_CODES)[number];

const FALLBACK_CODE: KnownErrorCode = "unexpected";

function isKnownErrorCode(code: string): code is KnownErrorCode {
  return KNOWN_ERROR_CODES.some((known) => known === code);
}

/** Translation key (namespace `common`) of the message for an error code. */
export function errorMessageKey(code: string): string {
  return `errors.${isKnownErrorCode(code) ? code : FALLBACK_CODE}`;
}
