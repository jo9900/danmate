import { invoke } from "@tauri-apps/api/core";

export interface ObsStatus {
  connected: boolean;
  version?: string;
  streaming: boolean;
}

/** Keychain account of the OBS WebSocket password; the backend reads it on connect. */
export const OBS_PASSWORD_ACCOUNT = "obs.password";

export const connectObs = (host: string, port: number) => invoke<ObsStatus>("obs_connect", { host, port });
export const getObsStatus = () => invoke<ObsStatus>("obs_status");
export const disconnectObs = () => invoke<void>("obs_disconnect");
export const pushObsStream = (server: string, key: string, start: boolean) =>
  invoke<void>("obs_push_stream", { server, key, start });
export const stopObsStream = () => invoke<void>("obs_stop_stream");
