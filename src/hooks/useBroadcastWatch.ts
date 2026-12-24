import { useEffect } from "react";
import { useBroadcastStore } from "../stores/broadcastStore";
import { useNavStore } from "../stores/navStore";
import { useSessionStore } from "../stores/sessionStore";

/** Fast enough for the level meters. */
const METER_INTERVAL_MS = 100;
const BACKGROUND_INTERVAL_MS = 1000;

/** Keeps the broadcast status up to date: closely on the go-live page, loosely elsewhere while live. */
export function useBroadcastWatch(): void {
  const isSupported = useBroadcastStore((state) => state.isSupported);
  const isLive = useSessionStore((state) => state.isLive);
  const isOnPage = useNavStore((state) => state.page === "goLive");

  useEffect(() => {
    void useBroadcastStore.getState().loadSupport();
  }, []);

  useEffect(() => {
    if (!isSupported || (!isLive && !isOnPage)) return;
    let isStopped = false;
    let timer: number | undefined;
    const watch = async () => {
      await useBroadcastStore.getState().refresh();
      if (isStopped) return;
      const isWatched = isOnPage && document.visibilityState === "visible";
      timer = window.setTimeout(() => void watch(), isWatched ? METER_INTERVAL_MS : BACKGROUND_INTERVAL_MS);
    };
    void watch();
    return () => {
      isStopped = true;
      window.clearTimeout(timer);
    };
  }, [isSupported, isLive, isOnPage]);
}
