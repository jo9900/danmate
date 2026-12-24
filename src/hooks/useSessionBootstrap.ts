import { useEffect } from "react";
import { connectDanmaku } from "../services/bilibili";
import { connectObs } from "../services/obs";
import { readSetting } from "../services/settings";
import { useLiveStore } from "../stores/liveStore";
import { useOverlayStore } from "../stores/overlayStore";
import { useSessionStore } from "../stores/sessionStore";
import { DEFAULT_OBS_HOST, DEFAULT_OBS_PORT, SETTING_KEYS } from "../stores/settingKeys";

/** Reconnects to OBS when the user connected successfully before. */
async function restoreObs(): Promise<void> {
  const session = useSessionStore.getState();
  await session.refreshObs();
  if (useSessionStore.getState().obs.connected) return;
  const shouldConnect = await readSetting(SETTING_KEYS.obsAutoConnect, false).catch(() => false);
  if (!shouldConnect) return;
  const host = await readSetting(SETTING_KEYS.obsHost, DEFAULT_OBS_HOST);
  const port = await readSetting(SETTING_KEYS.obsPort, DEFAULT_OBS_PORT);
  session.setObs(await connectObs(host, port));
}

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

/** Loads login, room, OBS and overlay state once when the app starts. */
export function useSessionBootstrap(): void {
  useEffect(() => {
    void restoreSession().catch(() => undefined);
    void useOverlayStore
      .getState()
      .refresh()
      .then(() => useOverlayStore.getState().restoreLock())
      .catch(() => undefined);
    void restoreObs().catch(() => undefined);
  }, []);
}
