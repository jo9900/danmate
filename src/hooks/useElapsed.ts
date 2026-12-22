import { useEffect, useState } from "react";
import dayjs from "dayjs";
import { formatElapsed } from "../utils/format";

const TICK_MS = 1000;

/** Time since `startedAtMs` as `HH:mm:ss`, updated every second; null without a start time. */
export function useElapsed(startedAtMs: number | null): string | null {
  const [nowMs, setNowMs] = useState(() => dayjs().valueOf());

  useEffect(() => {
    if (startedAtMs === null) return;
    setNowMs(dayjs().valueOf());
    const timer = window.setInterval(() => setNowMs(dayjs().valueOf()), TICK_MS);
    return () => window.clearInterval(timer);
  }, [startedAtMs]);

  return startedAtMs === null ? null : formatElapsed(nowMs - startedAtMs);
}
