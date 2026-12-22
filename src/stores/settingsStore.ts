import { create } from "zustand";
import { readSetting, writeSetting } from "../services/settings";

interface SettingsStore {
  /** Loaded values by key; a key that has no stored value is absent. */
  values: Record<string, unknown>;
  loaded: Record<string, boolean>;
  load: (key: string) => Promise<void>;
  update: (key: string, value: unknown) => void;
}

const pendingLoads = new Map<string, Promise<void>>();

/** One shared copy of every setting, so all components using a key stay in step. */
export const useSettingsStore = create<SettingsStore>((set, get) => ({
  values: {},
  loaded: {},
  load: (key) => {
    if (get().loaded[key]) return Promise.resolve();
    const pending = pendingLoads.get(key);
    if (pending) return pending;
    const request = readSetting<unknown>(key, undefined)
      .then((stored) => {
        if (stored !== undefined) set((state) => ({ values: { ...state.values, [key]: stored } }));
      })
      .catch(() => undefined)
      .finally(() => {
        pendingLoads.delete(key);
        set((state) => ({ loaded: { ...state.loaded, [key]: true } }));
      });
    pendingLoads.set(key, request);
    return request;
  },
  update: (key, value) => {
    set((state) => ({ values: { ...state.values, [key]: value }, loaded: { ...state.loaded, [key]: true } }));
    void writeSetting(key, value).catch(() => undefined);
  },
}));
