import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { guardWindowClose } from "../services/appWindow";
import { useBroadcastStore } from "../stores/broadcastStore";
import { useSessionStore } from "../stores/sessionStore";

/** Asks before quitting while the stream is live: closing the app cuts the picture off but does not end the stream. */
export function useCloseGuard(): void {
  const { t } = useTranslation("live");

  useEffect(() => {
    let isDisposed = false;
    let unlisten: (() => void) | undefined;
    guardWindowClose(() => {
      if (!useSessionStore.getState().isLive) return null;
      const isSending = useBroadcastStore.getState().status?.outlet != null;
      return { title: t("quit.title"), message: t(isSending ? "quit.messageSending" : "quit.message") };
    })
      .then((stop) => {
        if (isDisposed) stop();
        else unlisten = stop;
      })
      // Outside the desktop app there is no window to guard.
      .catch(() => undefined);
    return () => {
      isDisposed = true;
      unlisten?.();
    };
  }, [t]);
}
