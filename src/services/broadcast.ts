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

/** An area as shares of the picture, 0 to 1. */
export interface Place {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Alignment = "left" | "center" | "right";

export interface Caption {
  text: string;
  /** Pixels in a picture 1080 lines high. */
  fontSize: number;
  /** Red, green and blue, 0 to 255. */
  color: [number, number, number];
  isBold: boolean;
  hasBacking: boolean;
  alignment: Alignment;
}

export type ContentChoice =
  | { kind: "capture"; choice: PictureChoice }
  | { kind: "image"; file: string }
  | { kind: "text"; caption: Caption }
  | { kind: "chat" | "alerts" | "goal"; fontSize: number };

export interface SceneChoice {
  id: string;
  /** Visible items, the one at the back first. */
  items: { id: string; place: Place; content: ContentChoice }[];
}

export type PartState = "loading" | "showing" | "minimized" | "gone" | "failed";

/** A window, screen, picture or text of the scene on air. */
export interface PartStatus {
  id: string;
  state: PartState;
  /** Its own size, 0 while that is not known. Texts are measured at font size 100. */
  width: number;
  height: number;
}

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
  parts: PartStatus[];
  sounds: SoundStatus[];
  mixPeak: number;
  soundBreaks: number;
  encoder: EncoderStatus | null;
  /** Null while nothing is being sent. */
  outlet: OutletStatus | null;
  seconds: number;
}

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

/** Starts capturing. `onPicture` gets width and height, four bytes each, and then the picture as NV12. */
export async function openBroadcast(onPicture: (picture: ArrayBuffer) => void): Promise<void> {
  const preview = new Channel<ArrayBuffer>();
  preview.onmessage = onPicture;
  return inOrder("broadcast_open", { preview });
}

export const closeBroadcast = () => inOrder<void>("broadcast_close");
/** The size the preview is shown at, in pixels of the screen. */
export const setPreviewSize = (width: number, height: number) =>
  inOrder<void>("broadcast_set_preview_size", { width, height });
/** `fadeMs` only matters when another scene comes on. */
export const showBroadcastScene = (scene: SceneChoice, fadeMs: number) =>
  inOrder<void>("broadcast_show_scene", { scene, fadeMs });
/** Keeps a copy of a picture and returns the copy's name. */
export const addBroadcastImage = (path: string) => invoke<string>("broadcast_add_image", { path });
/** Deletes the copies that are not named. */
export const cleanBroadcastImages = (used: string[]) => invoke<void>("broadcast_clean_images", { used });
export const setBroadcastSounds = (choices: SoundChoice[]) => inOrder<void>("broadcast_set_sounds", { choices });
export const prepareBroadcast = (format: BroadcastFormat) => inOrder<void>("broadcast_prepare", { format });
export const connectBroadcast = (server: string, key: string) => inOrder<void>("broadcast_connect", { server, key });
export const stopBroadcast = () => inOrder<void>("broadcast_stop");
