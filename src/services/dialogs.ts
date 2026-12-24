import { open, save } from "@tauri-apps/plugin-dialog";

/** Opens the system save dialog; resolves to null when the user cancels. */
export const pickSavePath = (defaultPath: string) =>
  save({ defaultPath, filters: [{ name: "Log", extensions: ["log", "txt"] }] });

/** Asks for a downloaded voice archive; resolves to null when the user cancels. */
export const pickVoiceArchive = () =>
  open({ multiple: false, directory: false, filters: [{ name: "MeloTTS", extensions: ["zip", "bz2"] }] });

/** Asks for a folder; resolves to null when the user cancels. */
export const pickFolder = () => open({ multiple: false, directory: true });
