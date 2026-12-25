import { open, save } from "@tauri-apps/plugin-dialog";

/** Opens the system save dialog; resolves to null when the user cancels. */
export const pickSavePath = (defaultPath: string) =>
  save({ defaultPath, filters: [{ name: "Log", extensions: ["log", "txt"] }] });

const IMAGE_ENDINGS = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/** Opens the system file dialog for one picture; resolves to null when the user cancels. */
export const pickImagePath = (name: string) => open({ multiple: false, filters: [{ name, extensions: IMAGE_ENDINGS }] });

/** Asks for a downloaded voice archive; resolves to null when the user cancels. */
export const pickVoiceArchive = () =>
  open({ multiple: false, directory: false, filters: [{ name: "MeloTTS", extensions: ["zip", "bz2"] }] });

/** Asks for a folder; resolves to null when the user cancels. */
export const pickFolder = () => open({ multiple: false, directory: true });
