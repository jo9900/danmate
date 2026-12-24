import { useEffect } from "react";
import { connectDanmaku } from "../services/bilibili";
import { readSetting } from "../services/settings";
import { useLiveStore } from "../stores/liveStore";
import { useOverlayStore } from "../stores/overlayStore";
import { useSessionStore } from "../stores/sessionStore";
import { clearRetiredValues } from "../stores/retiredValues";
import { SETTING_KEYS } from "../stores/settingKeys";

/**
 * Loads login and room, then picks the chat connection up again when the app
 * was opened while the room is already live.
 */
async function restoreSession(): Promise<void> {
  await useSessionStore.getState().refresh();
  if (!useSessionStore.getState().isLive) return;
  if (useLiveStore.getState().connection.state !== "disconnected") return;
  const shouldConnect = await readSetting(SETTING_KEYS.connectChat, true).catch(() => true);
  if (shouldConnect) await connectDanmaku();
}

/** Loads login, room and overlay state once when the app starts. */
export function useSessionBootstrap(): void {
  useEffect(() => {
    void restoreSession().catch(() => undefined);
    void useOverlayStore
      .getState()
      .refresh()
      .then(() => useOverlayStore.getState().restoreLock())
      .catch(() => undefined);
    void clearRetiredValues().catch(() => undefined);
  }, []);
}
