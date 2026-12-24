import { deleteSecret } from "../services/secrets";
import { deleteSettings, readSetting, writeSetting } from "../services/settings";
import { SETTING_KEYS } from "./settingKeys";

/** Saved by versions that could connect to OBS. */
const RETIRED_ACCOUNT = "obs.password";
const RETIRED_SETTINGS = ["obs.host", "obs.port", "obs.autoPush", "obs.autoConnect"];

/** Removes what older versions saved about OBS, once. Tried again at the next start if it fails. */
export async function clearRetiredValues(): Promise<void> {
  if (await readSetting(SETTING_KEYS.areRetiredValuesCleared, false)) return;
  await deleteSecret(RETIRED_ACCOUNT);
  await deleteSettings(RETIRED_SETTINGS);
  await writeSetting(SETTING_KEYS.areRetiredValuesCleared, true);
}
