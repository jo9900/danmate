import dayjs from "dayjs";
import { create } from "zustand";
import {
  getBroadcastStatus,
  isBroadcastSupported,
  type BroadcastStatus,
  type SoundStatus,
} from "../services/broadcast";

/** Below this a sound counts as silence. */
const HEARD_FROM = 0.003;
const QUIET_AFTER_MS = 5000;

interface BroadcastStore {
  /** Whether this system can broadcast; null until known. */
  isSupported: boolean | null;
  status: BroadcastStatus | null;
  /** Sounds that work but have been silent for a while. */
  quietIds: string[];
  loadSupport: () => Promise<void>;
  refresh: () => Promise<void>;
}

const heardAtMs = new Map<string, number>();

function findQuiet(sounds: readonly SoundStatus[], nowMs: number): string[] {
  return sounds
    .filter(({ id, peak, state }) => {
      if (peak > HEARD_FROM || !heardAtMs.has(id)) heardAtMs.set(id, nowMs);
      return state === "open" && nowMs - (heardAtMs.get(id) ?? nowMs) > QUIET_AFTER_MS;
    })
    .map((sound) => sound.id);
}

export const useBroadcastStore = create<BroadcastStore>((set) => ({
  isSupported: null,
  status: null,
  quietIds: [],
  loadSupport: async () => {
    set({ isSupported: await isBroadcastSupported().catch(() => false) });
  },
  refresh: async () => {
    const status = await getBroadcastStatus().catch(() => null);
    set({ status, quietIds: findQuiet(status?.sounds ?? [], dayjs().valueOf()) });
  },
}));
