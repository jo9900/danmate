import { beforeEach, describe, expect, it } from "vitest";
import { canUseMelotts, useMelottsStore, whenMelottsStarted } from "./melottsStore";

describe("whenMelottsStarted", () => {
  beforeEach(() => useMelottsStore.setState({ status: { state: "starting" }, isOpenOnPage: true }));

  it("waits until it runs", async () => {
    const started = whenMelottsStarted();
    useMelottsStore.setState({ status: { state: "running" } });
    await expect(started).resolves.toBe(true);
  });

  it("gives up when it keeps crashing", async () => {
    const started = whenMelottsStarted();
    useMelottsStore.setState({ status: { state: "failed" } });
    await expect(started).resolves.toBe(false);
  });

  it("gives up when its settings are closed", async () => {
    const started = whenMelottsStarted();
    useMelottsStore.setState({ status: { state: "off" }, isOpenOnPage: false });
    await expect(started).resolves.toBe(false);
  });
});

describe("canUseMelotts", () => {
  it("allows choosing it while the files are still arriving", () => {
    expect(canUseMelotts({ state: "downloading", received: 1, total: 2 })).toBe(true);
    expect(canUseMelotts({ state: "missing", problem: null })).toBe(false);
    expect(canUseMelotts({ state: "unavailable" })).toBe(false);
  });
});
