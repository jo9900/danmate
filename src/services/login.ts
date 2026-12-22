import { invoke } from "@tauri-apps/api/core";

export interface QrCode {
  url: string;
  qrcodeKey: string;
}

export type QrPollState = "waiting" | "scanned" | "expired" | "done";

export interface LoginStatus {
  loggedIn: boolean;
  uid: string | null;
}

export const startQrLogin = () => invoke<QrCode>("login_qr_start");
export const pollQrLogin = (qrcodeKey: string) => invoke<QrPollState>("login_qr_poll", { qrcodeKey });
export const getLoginStatus = () => invoke<LoginStatus>("login_status");
export const logout = () => invoke<void>("logout");
