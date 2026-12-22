import { create } from "zustand";

export const SHORTCUT_ACTIONS = ["toggleLock", "toggleOverlay", "togglePause", "skipLine"] as const;
export type ShortcutAction = (typeof SHORTCUT_ACTIONS)[number];
export type ShortcutBindings = Record<ShortcutAction, string>;

export const DEFAULT_SHORTCUTS: ShortcutBindings = {
  toggleLock: "CmdOrCtrl+Shift+L",
  toggleOverlay: "CmdOrCtrl+Shift+D",
  togglePause: "CmdOrCtrl+Shift+P",
  skipLine: "CmdOrCtrl+Shift+K",
};

interface ShortcutStore {
  /** Actions whose shortcut the system refused to register. */
  failedActions: ShortcutAction[];
  /** True while the settings page waits for a new key combination; shortcuts are off meanwhile. */
  isCapturing: boolean;
  setFailedActions: (actions: ShortcutAction[]) => void;
  setCapturing: (isCapturing: boolean) => void;
}

export const useShortcutStore = create<ShortcutStore>((set) => ({
  failedActions: [],
  isCapturing: false,
  setFailedActions: (failedActions) => set({ failedActions }),
  setCapturing: (isCapturing) => set({ isCapturing }),
}));
