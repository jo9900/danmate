import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { CommandError } from "./commandError";

export { toCommandError, type CommandError } from "./commandError";

export interface RoomInfo {
  roomId: number;
  title: string;
  areaId: number;
  areaName: string;
  parentAreaId: number;
  parentAreaName: string;
  isLive: boolean;
  userName: string;
  followerCount: number;
}

export interface Area {
  id: number;
  name: string;
}

export interface AreaGroup {
  id: number;
  name: string;
  areas: Area[];
}

export interface StreamInfo {
  server: string;
  key: string;
  /** Set when the stream started but the new title could not be saved. */
  titleError?: CommandError;
}

export type CoverReview = "passed" | "reviewing" | "rejected" | "unknown";

export interface CoverInfo {
  /** Empty while the room has no cover. */
  url: string;
  review: CoverReview;
  /** Why the cover was rejected, in Bilibili's words. */
  reason?: string;
  /** Bilibili's notice when the title or cover currently keeps the room from going live. */
  startBlocked?: string;
}

/** `error` is still being retried; `stopped` stays down until the user connects again. */
export type DanmakuState = "disconnected" | "connecting" | "connected" | "error" | "stopped";

export interface DanmakuStatus {
  state: DanmakuState;
  detail?: string;
}

const DANMAKU_STATUS_EVENT = "danmaku-status";

export const getRoomInfo = () => invoke<RoomInfo>("room_info");
export const getAreaList = () => invoke<AreaGroup[]>("area_list");
export const startLive = (areaId: number, title: string) => invoke<StreamInfo>("live_start", { areaId, title });
/** Whether the face check asked for by the last refused start has been completed. */
export const isFaceAuthDone = () => invoke<boolean>("live_face_auth_done");
export const stopLive = () => invoke<void>("live_stop");
export const updateLiveTitle = (title: string) => invoke<void>("live_update_title", { title });
export const getCover = () => invoke<CoverInfo>("cover_info");
/** Uploads a base64-encoded JPEG and submits it as the room's cover. */
export const updateCover = (image: string) => invoke<CoverInfo>("cover_update", { image });
export const connectDanmaku = () => invoke<void>("danmaku_connect");
export const disconnectDanmaku = () => invoke<void>("danmaku_disconnect");
export const getDanmakuStatus = () => invoke<DanmakuStatus>("danmaku_status");

export function subscribeDanmakuStatus(handler: (status: DanmakuStatus) => void): Promise<UnlistenFn> {
  return listen<DanmakuStatus>(DANMAKU_STATUS_EVENT, (message) => handler(message.payload));
}
