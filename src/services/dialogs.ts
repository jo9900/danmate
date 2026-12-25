import { open, save } from "@tauri-apps/plugin-dialog";

/** Opens the system save dialog; resolves to null when the user cancels. */
export const pickSavePath = (defaultPath: string) =>
  save({ defaultPath, filters: [{ name: "Log", extensions: ["log", "txt"] }] });

const IMAGE_ENDINGS = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/** Opens the system file dialog for one picture; resolves to null when the user cancels. */
export const pickImagePath = (name: string) => open({ multiple: false, filters: [{ name, extensions: IMAGE_ENDINGS }] });

/** The archives, and the files that people recognize once an archive is unpacked. */
const VOICE_ENDINGS = ["zip", "bz2", "exe", "onnx"];

/** Asks for the downloaded voice; resolves to null when the user cancels. */
export const pickVoiceFile = (title: string) =>
  open({ title, multiple: false, directory: false, filters: [{ name: "MeloTTS", extensions: VOICE_ENDINGS }] });
