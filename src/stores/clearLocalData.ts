import { OBS_PASSWORD_ACCOUNT } from "../services/obs";
import { deleteSecret } from "../services/secrets";
import { clearSettings } from "../services/settings";
import { useSessionStore } from "./sessionStore";

/** Keychain accounts of the read-aloud providers named in the contract. */
const TTS_ACCOUNTS = ["tts.minimax", "tts.azure", "tts.elevenlabs", "tts.openai"];

/** Signs out and removes every secret and setting this app saved. Each step runs even if another fails. */
export async function clearLocalData(): Promise<void> {
  const accounts = [OBS_PASSWORD_ACCOUNT, ...TTS_ACCOUNTS];
  await Promise.allSettled([
    useSessionStore.getState().signOut(),
    ...accounts.map((account) => deleteSecret(account)),
    clearSettings(),
  ]);
  localStorage.clear();
}
