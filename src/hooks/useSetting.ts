import { useCallback, useEffect, useState } from "react";
import { readSetting, writeSetting } from "../services/settings";

/**
 * A persisted, non-secret setting. Returns the fallback until the stored value loads.
 * `fallback` must be a stable reference (a module-level constant).
 */
export function useSetting<T>(key: string, fallback: T): [T, (value: T) => void, boolean] {
  const [value, setValue] = useState<T>(fallback);
  const [isLoaded, setIsLoaded] = useState(false);

  useEffect(() => {
    let cancelled = false;
    readSetting(key, fallback)
      .then((stored) => {
        if (!cancelled) setValue(stored);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setIsLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [key, fallback]);

  const update = useCallback(
    (next: T) => {
      setValue(next);
      void writeSetting(key, next).catch(() => undefined);
    },
    [key],
  );

  return [value, update, isLoaded];
}
