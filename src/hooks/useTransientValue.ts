import { useCallback, useEffect, useRef, useState } from "react";

/** A value that clears itself after `durationMs`, for short confirmations such as "copied". */
export function useTransientValue<T>(durationMs: number): [T | null, (value: T) => void] {
  const [value, setValue] = useState<T | null>(null);
  const timerRef = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timerRef.current), []);

  const show = useCallback(
    (next: T) => {
      window.clearTimeout(timerRef.current);
      setValue(next);
      timerRef.current = window.setTimeout(() => setValue(null), durationMs);
    },
    [durationMs],
  );

  return [value, show];
}
