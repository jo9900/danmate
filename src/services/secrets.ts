import { invoke } from "@tauri-apps/api/core";

/** Keychain accounts the front end may manage: `tts.<providerId>` and `obs.password`. */
export const setSecret = (account: string, value: string) => invoke<void>("secret_set", { account, value });
export const hasSecret = (account: string) => invoke<boolean>("secret_has", { account });
export const deleteSecret = (account: string) => invoke<void>("secret_delete", { account });
