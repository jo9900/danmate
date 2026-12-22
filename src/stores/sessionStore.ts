import { create } from "zustand";
import {
  disconnectDanmaku,
  getAreaList,
  getRoomInfo,
  toCommandError,
  type AreaGroup,
  type CommandError,
  type RoomInfo,
  type StreamInfo,
} from "../services/bilibili";
import { getLoginStatus, logout, type LoginStatus } from "../services/login";
import { getObsStatus, type ObsStatus } from "../services/obs";
import { readSetting, writeSetting } from "../services/settings";
import { useLiveStore } from "./liveStore";
import { SETTING_KEYS } from "./settingKeys";

const LOGGED_OUT: LoginStatus = { loggedIn: false, uid: null };
const OBS_DISCONNECTED: ObsStatus = { connected: false, streaming: false };
const LOGIN_LOST_CODES = ["loginExpired", "notLoggedIn"];

interface SessionData {
  login: LoginStatus;
  /** True after the saved login stopped working; the go-live page then asks to scan again. */
  isLoginExpired: boolean;
  room: RoomInfo | null;
  /** Value of the live store's follow counter when `room` was fetched. */
  followsAtRoomFetch: number;
  isLive: boolean;
  liveStartedAtMs: number | null;
  /** Server address and stream key of the stream started here. Memory only: never persisted, never logged. */
  stream: StreamInfo | null;
  obs: ObsStatus;
  obsStartedByUs: boolean;
  overlayOpenedByUs: boolean;
  areaGroups: AreaGroup[];
  /** Outcome of the last start or stop: what stopped it, and what failed along the way. */
  flowError: CommandError | null;
  flowWarnings: CommandError[];
}

interface SessionActions {
  refresh: () => Promise<void>;
  refreshRoom: () => Promise<void>;
  loadAreas: () => Promise<void>;
  refreshObs: () => Promise<void>;
  signOut: () => Promise<void>;
  markLoginExpired: () => void;
  setLive: (stream: StreamInfo, startedAtMs: number) => void;
  setOffline: () => void;
  setObs: (obs: ObsStatus) => void;
  setFlowResult: (error: CommandError | null, warnings: CommandError[]) => void;
}

type SessionStore = SessionData & SessionActions;

const INITIAL: SessionData = {
  login: LOGGED_OUT,
  isLoginExpired: false,
  room: null,
  followsAtRoomFetch: 0,
  isLive: false,
  liveStartedAtMs: null,
  stream: null,
  obs: OBS_DISCONNECTED,
  obsStartedByUs: false,
  overlayOpenedByUs: false,
  areaGroups: [],
  flowError: null,
  flowWarnings: [],
};

const LOGGED_OUT_DATA: Partial<SessionData> = {
  login: LOGGED_OUT,
  room: null,
  isLive: false,
  liveStartedAtMs: null,
  stream: null,
  obsStartedByUs: false,
  overlayOpenedByUs: false,
};

function saveLiveStart(startedAtMs: number | null): void {
  void writeSetting(SETTING_KEYS.liveStartedAtMs, startedAtMs).catch(() => undefined);
}

export const useSessionStore = create<SessionStore>((set, get) => ({
  ...INITIAL,

  refresh: async () => {
    try {
      const login = await getLoginStatus();
      set(login.loggedIn ? { login, isLoginExpired: false } : LOGGED_OUT_DATA);
      if (!login.loggedIn) return;
    } catch {
      set(LOGGED_OUT_DATA);
      return;
    }
    await Promise.all([get().refreshRoom(), get().loadAreas()]);
  },

  refreshRoom: async () => {
    try {
      const room = await getRoomInfo();
      const followsAtRoomFetch = useLiveStore.getState().counters.follows;
      // A stream started here is trusted over the room info, which can lag behind.
      if (get().stream) return set({ room, followsAtRoomFetch });
      if (!room.isLive) {
        if (get().liveStartedAtMs !== null) saveLiveStart(null);
        return set({ room, followsAtRoomFetch, isLive: false, liveStartedAtMs: null });
      }
      const savedStart = await readSetting<number | null>(SETTING_KEYS.liveStartedAtMs, null).catch(() => null);
      set({ room, followsAtRoomFetch, isLive: true, liveStartedAtMs: get().liveStartedAtMs ?? savedStart });
    } catch (reason) {
      if (LOGIN_LOST_CODES.includes(toCommandError(reason).code)) get().markLoginExpired();
    }
  },

  loadAreas: async () => {
    if (get().areaGroups.length > 0) return;
    try {
      set({ areaGroups: await getAreaList() });
    } catch {
      // The picker shows that the list could not be loaded and offers a retry.
    }
  },

  refreshObs: async () => {
    try {
      set({ obs: await getObsStatus() });
    } catch {
      set({ obs: OBS_DISCONNECTED });
    }
  },

  signOut: async () => {
    await disconnectDanmaku().catch(() => undefined);
    await logout();
    set({ ...LOGGED_OUT_DATA, isLoginExpired: false, flowError: null, flowWarnings: [] });
  },

  markLoginExpired: () => set({ ...LOGGED_OUT_DATA, isLoginExpired: true }),

  setLive: (stream, startedAtMs) => {
    saveLiveStart(startedAtMs);
    set({ stream, isLive: true, liveStartedAtMs: startedAtMs });
  },

  setOffline: () => {
    saveLiveStart(null);
    set({ stream: null, isLive: false, liveStartedAtMs: null, obsStartedByUs: false, overlayOpenedByUs: false });
  },

  setObs: (obs) => set({ obs }),

  setFlowResult: (flowError, flowWarnings) => set({ flowError, flowWarnings }),
}));
