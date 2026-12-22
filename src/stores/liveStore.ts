import { create } from "zustand";
import type { DanmakuStatus } from "../services/bilibili";
import type { LiveEvent } from "../types/liveEvent";
import { applyLiveEvent, emptyLiveFeed, type LiveFeedState } from "./liveReducer";

interface LiveStore extends LiveFeedState {
  connection: DanmakuStatus;
  pushEvent: (event: LiveEvent) => void;
  setConnection: (status: DanmakuStatus) => void;
  /** Starts a new session: clears the feed and the counters, keeps the connection. */
  resetSession: () => void;
}

export const useLiveStore = create<LiveStore>((set) => ({
  ...emptyLiveFeed(),
  connection: { state: "disconnected" },
  pushEvent: (event) => set((state) => applyLiveEvent(state, event)),
  setConnection: (connection) => set({ connection }),
  resetSession: () => set(emptyLiveFeed()),
}));
