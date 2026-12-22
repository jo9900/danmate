import { useEffect } from "react";
import { connectObs } from "../services/obs";
import { readSetting } from "../services/settings";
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

/** Loads login, room, OBS and overlay state once when the app starts. */
export function useSessionBootstrap(): void {
  useEffect(() => {
    void useSessionStore.getState().refresh();
    void useOverlayStore.getState().refresh();
    void restoreObs().catch(() => undefined);
  }, []);
}
