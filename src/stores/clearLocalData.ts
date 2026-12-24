import { cleanBroadcastImages } from "../services/broadcast";
import { deleteSecret } from "../services/secrets";
import { clearSettings } from "../services/settings";
import { clearRetiredValues } from "./retiredValues";
import { useSessionStore } from "./sessionStore";

/** Keychain accounts of the read-aloud providers named in the contract. */
const TTS_ACCOUNTS = ["tts.minimax", "tts.azure", "tts.elevenlabs", "tts.openai"];

/** Signs out and removes every secret and setting this app saved. Each step runs even if another fails. */
export async function clearLocalData(): Promise<void> {
  await clearRetiredValues().catch(() => undefined);
  await Promise.allSettled([
    useSessionStore.getState().signOut(),
    ...TTS_ACCOUNTS.map((account) => deleteSecret(account)),
    clearSettings(),
    cleanBroadcastImages([]),
  ]);
  localStorage.clear();
}
