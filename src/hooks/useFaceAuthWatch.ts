import { useEffect, useRef, useState } from "react";
import dayjs from "dayjs";
import { isFaceAuthDone } from "../services/bilibili";

const CHECK_INTERVAL_MS = 5000;
/** Three minutes of checks, then the user continues by hand: requests to Bilibili are rationed. */
const MAX_CHECKS = 36;
/**
 * A start that is refused again right after a confirmed check must not turn
 * into a loop of start requests, so only one start per this long is automatic.
 */
const AUTO_CONTINUE_EVERY_MS = 10 * 60 * 1000;

let lastAutoContinueMs: number | null = null;

function mayContinueAutomatically(): boolean {
  const nowMs = dayjs().valueOf();
  if (lastAutoContinueMs !== null && nowMs - lastAutoContinueMs < AUTO_CONTINUE_EVERY_MS) return false;
  lastAutoContinueMs = nowMs;
  return true;
}

/**
 * While a face check is pending, asks Bilibili now and then whether it is
 * done and calls `onDone` once when it is. Returns false after it stopped
 * checking (too long, the lookup failed, or it already continued once), so
 * the screen can hand over to the button.
 */
export function useFaceAuthWatch(isPending: boolean, onDone: () => void): boolean {
  const [isWatching, setIsWatching] = useState(isPending);
  const onDoneRef = useRef(onDone);
  onDoneRef.current = onDone;

  useEffect(() => {
    const lastMs = lastAutoContinueMs;
    const isAllowed = lastMs === null || dayjs().valueOf() - lastMs >= AUTO_CONTINUE_EVERY_MS;
    setIsWatching(isPending && isAllowed);
    if (!isPending || !isAllowed) return;
    let checks = 0;
    let timer: number | undefined;
    let isCancelled = false;

    const check = async () => {
      checks += 1;
      const isDone = await isFaceAuthDone().catch(() => null);
      if (isCancelled) return;
      if (isDone === null || checks >= MAX_CHECKS) return setIsWatching(false);
      if (isDone) {
        setIsWatching(false);
        if (mayContinueAutomatically()) onDoneRef.current();
        return;
      }
      timer = window.setTimeout(() => void check(), CHECK_INTERVAL_MS);
    };

    timer = window.setTimeout(() => void check(), CHECK_INTERVAL_MS);
    return () => {
      isCancelled = true;
      window.clearTimeout(timer);
    };
  }, [isPending]);

  return isWatching;
}
