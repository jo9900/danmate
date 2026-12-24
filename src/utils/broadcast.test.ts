import { describe, expect, it } from "vitest";
import type { BroadcastStatus, OutletStatus } from "../services/broadcast";
import {
  DEFAULT_LAYOUT,
  findRepeatRisk,
  findTroubles,
  isSameInput,
  meterLevel,
  movePlace,
  resizePlace,
  suggestQuality,
  toFormat,
  type SavedSound,
} from "./broadcast";

const program = (name: string, patch: Partial<SavedSound> = {}): SavedSound => ({
  id: name,
  input: { kind: "program", program: name },
  label: name,
  isOutput: false,
  volume: 1,
  isMuted: false,
  ...patch,
});
const device = (label: string, isOutput: boolean): SavedSound => ({
  ...program(label),
  input: { kind: "device", deviceId: label },
  isOutput,
});

const OUTLET: OutletStatus = {
  state: "live",
  failure: "none",
  sentKbps: 6000,
  targetKbps: 6000,
  delayMs: 40,
  worstDelayMs: 60,
  skipped: 0,
  reconnects: 0,
};
const STATUS: BroadcastStatus = {
  picture: "showing",
  sounds: [],
  mixPeak: 0,
  soundBreaks: 0,
  encoder: null,
  outlet: OUTLET,
  seconds: 1,
};

describe("widget places", () => {
  it("stay inside the picture", () => {
    const moved = movePlace(DEFAULT_LAYOUT.chat, 1, -1);
    expect(moved.x + moved.width).toBeCloseTo(1);
    expect(moved.y).toBe(0);
    const large = resizePlace(DEFAULT_LAYOUT.chat, 5, 5);
    expect(large.x + large.width).toBeCloseTo(1);
    expect(resizePlace(DEFAULT_LAYOUT.chat, -5, -5).width).toBeGreaterThan(0);
  });
});

describe("findRepeatRisk", () => {
  it("accepts programs next to a microphone", () => {
    expect(findRepeatRisk([program("game.exe"), program("talk.exe"), device("Microphone", false)])).toBeNull();
  });

  it("warns when an output already carries a program", () => {
    const speakers = device("Speakers", true);
    expect(findRepeatRisk([speakers])).toBeNull();
    expect(findRepeatRisk([speakers, device("Microphone", false)])).toBeNull();
    expect(findRepeatRisk([speakers, program("game.exe")])).toEqual({ kind: "output", label: "Speakers" });
    expect(findRepeatRisk([speakers, program("game.exe", { isMuted: true })])).toBeNull();
  });

  it("warns about a virtual sound card next to a program", () => {
    const cable = device("CABLE Output (VB-Audio Virtual Cable)", false);
    expect(findRepeatRisk([cable])).toBeNull();
    expect(findRepeatRisk([cable, program("game.exe")])?.kind).toBe("virtualCard");
  });
});

describe("findTroubles", () => {
  it("is quiet when all is well", () => {
    expect(findTroubles(STATUS, true, 6000)).toEqual([]);
    expect(findTroubles({ ...STATUS, outlet: null }, false, 6000)).toEqual([]);
  });

  it("tells what is wrong while live", () => {
    const withOutlet = (patch: Partial<OutletStatus>) => ({ ...STATUS, outlet: { ...OUTLET, ...patch } });
    expect(findTroubles(null, true, 6000)).toEqual(["notSending"]);
    expect(findTroubles(withOutlet({ state: "reconnecting" }), true, 6000)).toEqual(["reconnecting"]);
    expect(findTroubles(withOutlet({ state: "failed", failure: "refused" }), true, 6000)).toEqual(["refused"]);
    expect(findTroubles(withOutlet({ state: "failed", failure: "network" }), true, 6000)).toEqual(["unreachable"]);
    expect(findTroubles(withOutlet({ targetKbps: 3000 }), true, 6000)).toEqual(["slowNetwork"]);
    expect(findTroubles({ ...STATUS, picture: "gone" }, true, 6000)).toEqual(["pictureGone"]);
    const encoder = { name: "", isHardware: true, encoded: 900, dropped: 100, delayMs: 20, cardMemoryMb: null };
    expect(findTroubles({ ...STATUS, encoder }, true, 6000)).toEqual(["slowComputer"]);
  });
});

describe("small helpers", () => {
  it("shows levels on a decibel scale", () => {
    expect(meterLevel(0)).toBe(0);
    expect(meterLevel(1)).toBe(1);
    expect(meterLevel(0.0316)).toBeCloseTo(0.5, 2);
    expect(meterLevel(3)).toBe(1);
  });

  it("compares inputs by what they capture", () => {
    expect(isSameInput({ kind: "program", program: "A.exe" }, { kind: "program", program: "a.exe" })).toBe(true);
    expect(isSameInput({ kind: "danmate" }, { kind: "device", deviceId: "1" })).toBe(false);
  });

  it("turns a quality into numbers", () => {
    expect(toFormat(suggestQuality("720p", "30"))).toEqual({ width: 1280, height: 720, fps: 30, videoKbps: 3000 });
  });
});
