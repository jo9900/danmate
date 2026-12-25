import { create } from "zustand";
import { getCover, toCommandError, updateCover, type CommandError, type CoverInfo } from "../services/bilibili";
import { useSessionStore } from "./sessionStore";

interface CoverStore {
  cover: CoverInfo | null;
  isLoading: boolean;
  hasLoadFailed: boolean;
  load: () => Promise<void>;
  /** Submits a new cover. Returns what went wrong, or null. */
  submit: (image: string) => Promise<CommandError | null>;
}

const EMPTY = { cover: null, isLoading: false, hasLoadFailed: false };

const currentUid = () => useSessionStore.getState().login.uid;

export const useCoverStore = create<CoverStore>((set, get) => ({
  ...EMPTY,

  load: async () => {
    if (get().isLoading) return;
    const uid = currentUid();
    set({ isLoading: true, hasLoadFailed: false });
    try {
      const cover = await getCover();
      if (currentUid() === uid) set({ cover, isLoading: false });
    } catch {
      if (currentUid() === uid) set({ isLoading: false, hasLoadFailed: true });
    }
  },

  submit: async (image) => {
    const uid = currentUid();
    try {
      const cover = await updateCover(image);
      if (currentUid() === uid) set({ cover, hasLoadFailed: false });
      return null;
    } catch (reason) {
      const error = toCommandError(reason);
      if (error.code === "loginExpired") useSessionStore.getState().markLoginExpired();
      return error;
    }
  },
}));

// A cover belongs to one account, so another login starts empty.
useSessionStore.subscribe((session, previous) => {
  if (session.login.uid !== previous.login.uid) useCoverStore.setState(EMPTY);
});
