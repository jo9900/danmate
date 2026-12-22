import { useCallback, useEffect } from "react";
import { useSettingsStore } from "../stores/settingsStore";

/**
 * A persisted, non-secret setting. Returns the fallback until the stored value loads.
 * Every component using the same key sees the same value.
 */
export function useSetting<T>(key: string, fallback: T): [T, (value: T) => void, boolean] {
  const stored = useSettingsStore((state) => state.values[key]);
  const isLoaded = useSettingsStore((state) => state.loaded[key] === true);
  const load = useSettingsStore((state) => state.load);
  const updateStored = useSettingsStore((state) => state.update);

  useEffect(() => {
    void load(key);
  }, [key, load]);

  const update = useCallback((next: T) => updateStored(key, next), [key, updateStored]);

  // The store holds values of every setting type; the key decides which one this is.
  const value = stored === undefined ? fallback : (stored as T);
  return [value, update, isLoaded];
}
