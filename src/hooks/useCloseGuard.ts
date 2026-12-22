import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { guardWindowClose } from "../services/appWindow";
import { useSessionStore } from "../stores/sessionStore";

/** Asks before quitting while the stream is live: closing the app does not end the stream. */
export function useCloseGuard(): void {
  const { t } = useTranslation("live");

  useEffect(() => {
    let isDisposed = false;
    let unlisten: (() => void) | undefined;
    guardWindowClose(() => {
      if (!useSessionStore.getState().isLive) return null;
      return { title: t("quit.title"), message: t("quit.message") };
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
