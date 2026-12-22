import { create } from "zustand";
import { getOverlayStatus, hideOverlay, setOverlayLocked, showOverlay, type OverlayStatus } from "../services/overlay";

interface OverlayStore {
  status: OverlayStatus;
  refresh: () => Promise<void>;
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
  setVisible: async (visible) => {
    await (visible ? showOverlay() : hideOverlay());
    set((state) => ({ status: { ...state.status, visible } }));
  },
  setLocked: async (locked) => {
    await setOverlayLocked(locked);
    set((state) => ({ status: { ...state.status, locked } }));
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
