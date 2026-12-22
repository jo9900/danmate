import { writeText } from "@tauri-apps/plugin-clipboard-manager";

export const copyText = (text: string) => writeText(text);
