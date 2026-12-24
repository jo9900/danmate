import { create } from "zustand";
import { getOverlayStatus, hideOverlay, setOverlayLocked, showOverlay, type OverlayStatus } from "../services/overlay";
import { readSetting, writeSetting } from "../services/settings";
import { SETTING_KEYS } from "./settingKeys";

interface OverlayStore {
  status: OverlayStatus;
  refresh: () => Promise<void>;
  /** Puts the lock back the way it was left in the last run; the backend starts unlocked. */
  restoreLock: () => Promise<void>;
  /** Rejects with the backend error when the window cannot be shown or hidden. */
  setVisible: (visible: boolean) => Promise<void>;
  setLocked: (locked: boolean) => Promise<void>;
  /** Fire-and-forget versions for buttons and shortcuts; a failure leaves the status unchanged. */
  toggleVisible: () => void;
  toggleLocked: () => void;
}

export const useOverlayStore = create<OverlayStore>((set, get) => ({
  status: { visible: false, locked: false },
  refresh: async () => {
    try {
      set({ status: await getOverlayStatus() });
    } catch {
      // Not running inside the desktop app: keep the last known status.
    }
  },
  restoreLock: async () => {
    const wasLocked = await readSetting(SETTING_KEYS.overlayLocked, false).catch(() => false);
    if (!wasLocked || get().status.locked) return;
    await setOverlayLocked(true);
    set((state) => ({ status: { ...state.status, locked: true } }));
  },
  setVisible: async (visible) => {
    await (visible ? showOverlay() : hideOverlay());
    set((state) => ({ status: { ...state.status, visible } }));
  },
  setLocked: async (locked) => {
    await setOverlayLocked(locked);
    set((state) => ({ status: { ...state.status, locked } }));
    void writeSetting(SETTING_KEYS.overlayLocked, locked).catch(() => undefined);
  },
  toggleVisible: () => {
    void get()
      .setVisible(!get().status.visible)
      .catch(() => undefined);
  },
  toggleLocked: () => {
    void get()
      .setLocked(!get().status.locked)
      .catch(() => undefined);
  },
}));
