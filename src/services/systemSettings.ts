import { openUrl } from "@tauri-apps/plugin-opener";

/** The Windows page that lets desktop apps use the microphone. */
export const openMicrophoneSettings = () => openUrl("ms-settings:privacy-microphone");
