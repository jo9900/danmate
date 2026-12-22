/** Failures that will not go away until the user changes the provider's settings or key. */
const BLOCKING_CODES: readonly string[] = ["noKey", "authFailed", "quota"];
/** Failures in a row before the provider is left alone for a while. */
export const FAILURES_BEFORE_COOLDOWN = 3;
export const COOLDOWN_MS = 3 * 60 * 1000;

export interface ProviderHealth {
  /** False while the provider should not be called and the system voice reads instead. */
  isUsable(nowMs: number): boolean;
  /** Records how a line read by the provider ended; `undefined` means it was read normally. */
  report(errorCode: string | undefined, nowMs: number): void;
  /** Why the provider is not being used; null while it is usable. */
  lastErrorCode(): string | null;
  /** Call when the provider, its settings or its key changed. */
  reset(): void;
}

/**
 * Keeps a failing provider from slowing every line down: after a few
 * failures in a row it is skipped for a few minutes, and after a failure
 * that needs the user (no key, wrong key, no credit) until `reset`.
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
        return;
      }
      errorCode = code;
      if (BLOCKING_CODES.includes(code)) {
        isBlocked = true;
        return;
      }
      consecutiveFailures += 1;
      if (consecutiveFailures >= FAILURES_BEFORE_COOLDOWN) pausedUntilMs = nowMs + COOLDOWN_MS;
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
