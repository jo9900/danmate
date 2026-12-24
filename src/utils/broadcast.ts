import type {
  BroadcastFormat,
  BroadcastStatus,
  PictureLayout,
  SoundInput,
  WidgetPlace,
} from "../services/broadcast";

/** The picture as remembered between runs. A window's handle is only good until the window closes. */
export type SavedPicture = { kind: "window"; program: string; title: string } | { kind: "screen"; name: string };

export interface SavedSound {
  id: string;
  input: SoundInput;
  label: string;
  /** Plays everything the computer sends to one output. */
  isOutput: boolean;
  volume: number;
  isMuted: boolean;
}

export type Resolution = "1080p" | "720p";
export type FrameRate = "60" | "30";

export interface Quality {
  resolution: Resolution;
  fps: FrameRate;
  videoKbps: number;
}

const SIZES: Record<Resolution, { width: number; height: number }> = {
  "1080p": { width: 1920, height: 1080 },
  "720p": { width: 1280, height: 720 },
};

const SUGGESTED_KBPS: Record<Resolution, Record<FrameRate, number>> = {
  "1080p": { "60": 6000, "30": 4500 },
  "720p": { "60": 4500, "30": 3000 },
};

export const BITRATE_RANGE_KBPS = { min: 1000, max: 10_000, step: 500 } as const;

export function suggestQuality(resolution: Resolution, fps: FrameRate): Quality {
  return { resolution, fps, videoKbps: SUGGESTED_KBPS[resolution][fps] };
}

export const DEFAULT_QUALITY = suggestQuality("1080p", "60");

export function toFormat({ resolution, fps, videoKbps }: Quality): BroadcastFormat {
  return { ...SIZES[resolution], fps: Number(fps), videoKbps };
}

export type WidgetId = "chat" | "alerts" | "goal";
export const WIDGET_IDS: readonly WidgetId[] = ["chat", "alerts", "goal"];
export const PICTURE_FONT_RANGE = { min: 18, max: 56 } as const;

export const DEFAULT_LAYOUT: PictureLayout = {
  fontSize: 30,
  chat: { isOn: true, x: 0.72, y: 0.32, width: 0.26, height: 0.5 },
  alerts: { isOn: true, x: 0.3, y: 0.05, width: 0.4, height: 0.24 },
  goal: { isOn: false, x: 0.02, y: 0.86, width: 0.4, height: 0.12 },
};

const SMALLEST_SHARE = 0.08;

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** Moves a widget without letting it leave the picture. */
export function movePlace(place: WidgetPlace, dx: number, dy: number): WidgetPlace {
  return {
    ...place,
    x: clamp(place.x + dx, 0, 1 - place.width),
    y: clamp(place.y + dy, 0, 1 - place.height),
  };
}

/** Drags the lower right corner. */
export function resizePlace(place: WidgetPlace, dx: number, dy: number): WidgetPlace {
  return {
    ...place,
    width: clamp(place.width + dx, SMALLEST_SHARE, 1 - place.x),
    height: clamp(place.height + dy, SMALLEST_SHARE, 1 - place.y),
  };
}

export function isSameInput(a: SoundInput, b: SoundInput): boolean {
  if (a.kind === "program") return b.kind === "program" && a.program.toLowerCase() === b.program.toLowerCase();
  if (a.kind === "device") return b.kind === "device" && a.deviceId === b.deviceId;
  return b.kind === "danmate";
}

const VIRTUAL_CARD = /cable|voicemeeter|vb-audio|virtual/i;

export type RepeatRisk = { kind: "output" | "virtualCard"; label: string } | null;

/**
 * Whether the audience may hear something twice: an output already carries every
 * program that plays there, and a virtual sound card whatever is sent through it.
 */
export function findRepeatRisk(sounds: readonly SavedSound[]): RepeatRisk {
  const heard = sounds.filter((sound) => !sound.isMuted);
  const output = heard.find((sound) => sound.isOutput);
  const played = heard.filter((sound) => sound.isOutput || sound.input.kind !== "device");
  if (output && played.length > 1) return { kind: "output", label: output.label };
  const card = heard.find((sound) => sound.input.kind === "device" && VIRTUAL_CARD.test(sound.label));
  if (card && heard.some((sound) => sound.input.kind === "program")) return { kind: "virtualCard", label: card.label };
  return null;
}

const QUIETEST_DB = -60;

/** Position on a level meter, 0 to 1, for a linear peak. */
export function meterLevel(peak: number): number {
  if (peak <= 0) return 0;
  return clamp(1 - (20 * Math.log10(peak)) / QUIETEST_DB, 0, 1);
}

export type Trouble =
  | "notSending"
  | "refused"
  | "unreachable"
  | "reconnecting"
  | "pictureGone"
  | "pictureFailed"
  | "pictureMinimized"
  | "slowNetwork"
  | "slowComputer";

/** Troubles the audience notices at once. */
const SERIOUS: readonly Trouble[] = ["notSending", "refused", "unreachable", "reconnecting", "pictureGone", "pictureFailed"];

export function isSerious(trouble: Trouble): boolean {
  return SERIOUS.includes(trouble);
}

const PICTURE_TROUBLES: Partial<Record<BroadcastStatus["picture"], Trouble>> = {
  gone: "pictureGone",
  failed: "pictureFailed",
  minimized: "pictureMinimized",
};
const SLOW_NETWORK_SHARE = 0.75;
const SLOW_COMPUTER_SHARE = 0.03;
const ENOUGH_PICTURES = 300;

function findLineTrouble(status: BroadcastStatus | null, wantedKbps: number): Trouble | null {
  const outlet = status?.outlet;
  if (!outlet) return "notSending";
  if (outlet.state === "failed") return outlet.failure === "refused" ? "refused" : "unreachable";
  if (outlet.state === "reconnecting") return "reconnecting";
  return outlet.targetKbps < wantedKbps * SLOW_NETWORK_SHARE ? "slowNetwork" : null;
}

/** What is wrong right now, the most important first. The line only matters while live. */
export function findTroubles(status: BroadcastStatus | null, isLive: boolean, wantedKbps: number): Trouble[] {
  const troubles: (Trouble | null | undefined)[] = [
    isLive ? findLineTrouble(status, wantedKbps) : null,
    status && PICTURE_TROUBLES[status.picture],
  ];
  const encoder = status?.encoder;
  if (isLive && encoder) {
    const all = encoder.encoded + encoder.dropped;
    if (all > ENOUGH_PICTURES && encoder.dropped / all > SLOW_COMPUTER_SHARE) troubles.push("slowComputer");
  }
  return troubles.filter((trouble) => trouble != null);
}
