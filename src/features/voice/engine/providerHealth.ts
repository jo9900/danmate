/** Failures that will not go away until the user changes the provider's settings or key. */
const BLOCKING_CODES: readonly string[] = ["noKey", "authFailed"];
/** Failures in a row, of the kinds not listed below, before the provider is left alone for a while. */
export const FAILURES_BEFORE_COOLDOWN = 3;
export const COOLDOWN_MS = 60 * 1000;
/** A rate limit lifts within the minute, so the provider is tried again soon. */
export const RATE_LIMIT_COOLDOWN_MS = 30 * 1000;
/** No credit: asking again for every line is pointless, but the user may top up meanwhile. */
export const QUOTA_COOLDOWN_MS = 10 * 60 * 1000;

/**
 * Failures that say nothing about the provider: it refused this one text, or
 * the audio it sent could not be played here. A local voice that is not
 * running says so at once, so asking again costs nothing and it is used again
 * as soon as it is back. These neither count nor clear.
 */
const NEUTRAL_CODES: readonly string[] = ["rejected", "playback", "notRunning"];

const IMMEDIATE_COOLDOWN_MS: Record<string, number> = {
  rateLimited: RATE_LIMIT_COOLDOWN_MS,
  quota: QUOTA_COOLDOWN_MS,
};

/** What a reported failure led to, for the log. */
export interface HealthChange {
  /** How long the provider is skipped from now; null when it stays in use. */
  pausedMs: number | null;
  /** True when it is skipped until the settings or the key change. */
  isBlocked: boolean;
}

const NO_CHANGE: HealthChange = { pausedMs: null, isBlocked: false };

export interface ProviderHealth {
  /** False while the provider should not be called and the system voice reads instead. */
  isUsable(nowMs: number): boolean;
  /** Records how a line read by the provider ended; `undefined` means it was read normally. */
  report(errorCode: string | undefined, nowMs: number): HealthChange;
  /** Why the provider is not being used; null while it is usable. */
  lastErrorCode(): string | null;
  /** Call when the provider, its settings or its key changed. */
  reset(): void;
}

/**
 * Keeps a failing provider from slowing every line down. It is skipped for
 * a short while after a rate limit, for longer after running out of credit
 * or after several other failures in a row, and until `reset` after a
 * failure only the user can fix (no key, wrong key).
 */
export function createProviderHealth(): ProviderHealth {
  let consecutiveFailures = 0;
  let pausedUntilMs = 0;
  let isBlocked = false;
  let errorCode: string | null = null;

  return {
    isUsable(nowMs) {
      if (isBlocked) return false;
      if (nowMs < pausedUntilMs) return false;
      if (pausedUntilMs !== 0) {
        // One more try: a single failure now pauses the provider again.
        pausedUntilMs = 0;
        consecutiveFailures = FAILURES_BEFORE_COOLDOWN - 1;
        errorCode = null;
      }
      return true;
    },

    report(code, nowMs) {
      if (code === undefined) {
        consecutiveFailures = 0;
        errorCode = null;
        return NO_CHANGE;
      }
      if (NEUTRAL_CODES.includes(code)) return NO_CHANGE;
      errorCode = code;
      if (BLOCKING_CODES.includes(code)) {
        isBlocked = true;
        return { pausedMs: null, isBlocked: true };
      }
      consecutiveFailures += 1;
      const immediateMs = IMMEDIATE_COOLDOWN_MS[code];
      if (immediateMs === undefined && consecutiveFailures < FAILURES_BEFORE_COOLDOWN) return NO_CHANGE;
      const pausedMs = immediateMs ?? COOLDOWN_MS;
      pausedUntilMs = nowMs + pausedMs;
      return { pausedMs, isBlocked: false };
    },

    lastErrorCode: () => errorCode,

    reset() {
      consecutiveFailures = 0;
      pausedUntilMs = 0;
      isBlocked = false;
      errorCode = null;
    },
  };
}
