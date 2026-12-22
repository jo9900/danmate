import { useEffect } from "react";
import { getDanmakuStatus, subscribeDanmakuStatus } from "../services/bilibili";
import { subscribeLiveEvents, type UnlistenFn } from "../services/liveEvents";
import { useLiveStore } from "../stores/liveStore";

/** Keeps a subscription alive for the lifetime of the caller; safe when the subscribe call rejects. */
function useSubscription(subscribe: () => Promise<UnlistenFn>): void {
  useEffect(() => {
    let isDisposed = false;
    let unlisten: UnlistenFn | undefined;
    subscribe()
      .then((stop) => {
        if (isDisposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      isDisposed = true;
      unlisten?.();
    };
  }, [subscribe]);
}

const subscribeEvents = () => subscribeLiveEvents((event) => useLiveStore.getState().pushEvent(event));
const subscribeStatus = () => subscribeDanmakuStatus((status) => useLiveStore.getState().setConnection(status));

/** Feeds the live store from the backend's event stream and chat connection status. */
export function useLiveEventsFeed(): void {
  useSubscription(subscribeEvents);
  useSubscription(subscribeStatus);

  useEffect(() => {
    getDanmakuStatus()
      .then((status) => useLiveStore.getState().setConnection(status))
      .catch(() => undefined);
  }, []);
}
