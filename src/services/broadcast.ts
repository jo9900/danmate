import { Channel, invoke } from "@tauri-apps/api/core";

export interface WindowItem {
  handle: number;
  title: string;
  program: string;
}

export interface ScreenItem {
  name: string;
  width: number;
  height: number;
}

export interface SoundProgram {
  program: string;
  label: string;
  hasSound: boolean;
}

export interface SoundDevice {
  id: string;
  name: string;
  /** An output is captured with everything it plays. */
  isOutput: boolean;
}

export interface BroadcastSources {
  windows: WindowItem[];
  screens: ScreenItem[];
  programs: SoundProgram[];
  devices: SoundDevice[];
}

export type PictureChoice =
  | { kind: "window"; handle: number | null; program: string; title: string }
  | { kind: "screen"; name: string };

export type SoundInput =
  | { kind: "program"; program: string }
  | { kind: "device"; deviceId: string }
  | { kind: "danmate" };

export interface SoundChoice {
  id: string;
  input: SoundInput;
  /** 1 leaves the sound as it is, 2 is the most. */
  volume: number;
  isMuted: boolean;
}

export interface BroadcastFormat {
  width: number;
  height: number;
  fps: number;
  videoKbps: number;
}

/** A widget's area as shares of the picture, 0 to 1. */
export interface WidgetPlace {
  isOn: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PictureLayout {
  /** Pixels in a picture 1080 lines high. */
  fontSize: number;
  chat: WidgetPlace;
  alerts: WidgetPlace;
  goal: WidgetPlace;
}

export type PictureState = "none" | "showing" | "minimized" | "gone" | "failed";
export type SoundState = "open" | "waiting" | "denied" | "failed";

export interface SoundStatus {
  id: string;
  state: SoundState;
  /** Loudest sample since the last question, 0 to about 1. */
  peak: number;
}

export interface EncoderStatus {
  name: string;
  isHardware: boolean;
  encoded: number;
  dropped: number;
  /** From the screen to the finished picture. */
  delayMs: number;
  cardMemoryMb: number | null;
}

export interface OutletStatus {
  state: "connecting" | "live" | "reconnecting" | "failed";
  failure: "none" | "refused" | "network";
  sentKbps: number;
  targetKbps: number;
  /** From the screen to handing the picture to the network. */
  delayMs: number;
  worstDelayMs: number;
  skipped: number;
  reconnects: number;
}

export interface BroadcastStatus {
  picture: PictureState;
  sounds: SoundStatus[];
  mixPeak: number;
  soundBreaks: number;
  encoder: EncoderStatus | null;
  /** Null while nothing is being sent. */
  outlet: OutletStatus | null;
  seconds: number;
}

export const PREVIEW_WIDTH = 640;
export const PREVIEW_HEIGHT = 360;

let lastCall: Promise<unknown> = Promise.resolve();

/** Commands that depend on each other's order wait for the one before. */
function inOrder<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const call = lastCall.catch(() => undefined).then(() => invoke<T>(command, args));
  lastCall = call;
  return call;
}

export const isBroadcastSupported = () => invoke<boolean>("broadcast_supported");
export const getBroadcastSources = () => invoke<BroadcastSources>("broadcast_sources");
export const getBroadcastStatus = () => invoke<BroadcastStatus | null>("broadcast_status");

/** Starts capturing. `onPicture` gets the broadcast picture as RGBA, `PREVIEW_WIDTH` by `PREVIEW_HEIGHT`. */
export async function openBroadcast(onPicture: (pixels: ArrayBuffer) => void): Promise<void> {
  const preview = new Channel<ArrayBuffer>();
  preview.onmessage = onPicture;
  return inOrder("broadcast_open", { preview });
}

export const closeBroadcast = () => inOrder<void>("broadcast_close");
export const setBroadcastPicture = (choice: PictureChoice | null) => inOrder<void>("broadcast_set_picture", { choice });
export const setBroadcastSounds = (choices: SoundChoice[]) => inOrder<void>("broadcast_set_sounds", { choices });
export const setBroadcastLayout = (layout: PictureLayout) => inOrder<void>("broadcast_set_layout", { layout });
export const prepareBroadcast = (format: BroadcastFormat) => inOrder<void>("broadcast_prepare", { format });
export const connectBroadcast = (server: string, key: string) => inOrder<void>("broadcast_connect", { server, key });
export const stopBroadcast = () => inOrder<void>("broadcast_stop");
