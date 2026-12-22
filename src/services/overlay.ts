import { invoke } from "@tauri-apps/api/core";

export interface OverlayStatus {
  visible: boolean;
  locked: boolean;
}

export const showOverlay = () => invoke<void>("overlay_show");
export const hideOverlay = () => invoke<void>("overlay_hide");
export const setOverlayLocked = (locked: boolean) => invoke<void>("overlay_set_locked", { locked });
export const getOverlayStatus = () => invoke<OverlayStatus>("overlay_status");
