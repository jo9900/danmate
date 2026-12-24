import { openUrl } from "@tauri-apps/plugin-opener";

export const REPO_URL = "https://github.com/jo9900/streamerpal";
export const ISSUES_URL = `${REPO_URL}/issues`;
export const LICENSE_URL = `${REPO_URL}/blob/release/LICENSE`;

export const openExternal = (url: string) => openUrl(url);
