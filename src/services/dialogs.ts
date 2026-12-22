import { save } from "@tauri-apps/plugin-dialog";

/** Opens the system save dialog; resolves to null when the user cancels. */
export const pickSavePath = (defaultPath: string) =>
  save({ defaultPath, filters: [{ name: "Log", extensions: ["log", "txt"] }] });
