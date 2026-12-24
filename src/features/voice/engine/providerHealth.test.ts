import { describe, expect, it } from "vitest";
import {
  COOLDOWN_MS,
  FAILURES_BEFORE_COOLDOWN,
  QUOTA_COOLDOWN_MS,
  RATE_LIMIT_COOLDOWN_MS,
  createProviderHealth,
} from "./providerHealth";

describe("provider health", () => {
  it("skips the provider for a while after several failures in a row", () => {
    const health = createProviderHealth();
    for (let index = 0; index < FAILURES_BEFORE_COOLDOWN - 1; index += 1) health.report("network", 1000);
    expect(health.isUsable(1000)).toBe(true);
    health.report("network", 1000);
    expect(health.isUsable(1000)).toBe(false);
    expect(health.lastErrorCode()).toBe("network");
    expect(health.isUsable(1000 + COOLDOWN_MS - 1)).toBe(false);
    expect(health.isUsable(1000 + COOLDOWN_MS)).toBe(true);
    expect(health.lastErrorCode()).toBeNull();
  });

  it("starts counting again after a line that was read normally", () => {
    const health = createProviderHealth();
    health.report("network", 0);
    health.report("network", 0);
    health.report(undefined, 0);
    health.report("network", 0);
    expect(health.isUsable(0)).toBe(true);
  });

  it("allows one try after the pause and pauses again if that try fails", () => {
    const health = createProviderHealth();
    for (let index = 0; index < FAILURES_BEFORE_COOLDOWN; index += 1) health.report("unexpected", 0);
    expect(health.isUsable(COOLDOWN_MS)).toBe(true);
    health.report("unexpected", COOLDOWN_MS);
    expect(health.isUsable(COOLDOWN_MS)).toBe(false);
  });

  it("comes back by itself shortly after a rate limit", () => {
    const health = createProviderHealth();
    expect(health.report("rateLimited", 0)).toEqual({ pausedMs: RATE_LIMIT_COOLDOWN_MS, isBlocked: false });
    expect(health.isUsable(RATE_LIMIT_COOLDOWN_MS - 1)).toBe(false);
    expect(health.isUsable(RATE_LIMIT_COOLDOWN_MS)).toBe(true);
  });

  it("is tried again later after running out of credit", () => {
    const health = createProviderHealth();
    health.report("quota", 0);
    expect(health.isUsable(QUOTA_COOLDOWN_MS - 1)).toBe(false);
    expect(health.isUsable(QUOTA_COOLDOWN_MS)).toBe(true);
  });

  it.each(["rejected", "playback"])("does not hold a %s failure against the provider", (code) => {
    const health = createProviderHealth();
    for (let index = 0; index < FAILURES_BEFORE_COOLDOWN * 3; index += 1) {
      expect(health.report(code, 0)).toEqual({ pausedMs: null, isBlocked: false });
    }
    expect(health.isUsable(0)).toBe(true);
  });

  it.each(["network", "unexpected", "rateLimited", "quota", "noSystemVoice", "anything-new"])(
    "always comes back by itself after %s failures, without a settings change",
    (code) => {
      const health = createProviderHealth();
      for (let index = 0; index < 20; index += 1) health.report(code, 0);
      expect(health.isUsable(0)).toBe(false);
      expect(health.isUsable(QUOTA_COOLDOWN_MS)).toBe(true);
      // The try after the pause fails as well: it must still come back later.
      health.report(code, QUOTA_COOLDOWN_MS);
      expect(health.isUsable(QUOTA_COOLDOWN_MS * 2)).toBe(true);
    },
  );

  it.each(["noKey", "authFailed"])("stops using the provider after %s until it is reset", (code) => {
    const health = createProviderHealth();
    health.report(code, 0);
    expect(health.isUsable(0)).toBe(false);
    expect(health.isUsable(COOLDOWN_MS * 100)).toBe(false);
    health.reset();
    expect(health.isUsable(0)).toBe(true);
  });
});
