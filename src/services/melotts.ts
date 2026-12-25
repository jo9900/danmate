import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type MelottsProblem = "download" | "damaged" | "wrongFile" | "disk";

/** The voice that runs on this computer. `unavailable` means this build comes without it. */
export type MelottsStatus =
  | { state: "unavailable" | "unpacking" | "off" | "starting" | "running" | "failed" }
  | { state: "missing"; problem: MelottsProblem | null }
  | { state: "downloading"; received: number; total: number };

/** The same address the backend downloads from. */
export const MELOTTS_DOWNLOAD_URL =
  "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-melo-tts-zh_en.tar.bz2";

const STATUS_EVENT = "melotts-status";

export const getMelottsStatus = () => invoke<MelottsStatus>("melotts_status");
export const subscribeMelottsStatus = (handler: (status: MelottsStatus) => void): Promise<UnlistenFn> =>
  listen<MelottsStatus>(STATUS_EVENT, (message) => handler(message.payload));

/** True keeps it running in the background, false ends it. */
export const setMelottsWanted = (isWanted: boolean) => invoke<void>("melotts_set_wanted", { isWanted });
export const downloadMelotts = () => invoke<void>("melotts_download");
export const cancelMelottsDownload = () => invoke<void>("melotts_cancel_download");
/** `path` is an archive, a folder that already holds the voice files, or a file in such a folder. */
export const installMelottsFrom = (path: string) => invoke<void>("melotts_install_from", { path });
export const removeMelotts = () => invoke<void>("melotts_remove");
