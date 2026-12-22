import { useEffect } from "react";
import { getDanmakuStatus, subscribeDanmakuStatus, type DanmakuStatus } from "../services/bilibili";
import { subscribeLiveEvents, type UnlistenFn } from "../services/liveEvents";
import { useLiveStore } from "../stores/liveStore";
import { useSessionStore } from "../stores/sessionStore";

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
const LOGIN_LOST_DETAILS = ["loginExpired", "notLoggedIn"];

/** A chat connection that stopped because the login no longer works sends the user back to the QR code. */
function applyStatus(status: DanmakuStatus): void {
  useLiveStore.getState().setConnection(status);
  const isLoginLost = status.state === "stopped" && LOGIN_LOST_DETAILS.includes(status.detail ?? "");
  if (isLoginLost) useSessionStore.getState().markLoginExpired();
}

const subscribeStatus = () => subscribeDanmakuStatus(applyStatus);

/** Feeds the live store from the backend's event stream and chat connection status. */
export function useLiveEventsFeed(): void {
  useSubscription(subscribeEvents);
  useSubscription(subscribeStatus);

  useEffect(() => {
    getDanmakuStatus()
      .then(applyStatus)
      .catch(() => undefined);
  }, []);
}
