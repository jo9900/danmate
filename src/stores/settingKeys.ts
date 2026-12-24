/** Keys of the non-secret settings kept in the settings store file. */
export const SETTING_KEYS = {
  goLiveTitle: "goLive.title",
  goLiveArea: "goLive.area",
  recentAreas: "goLive.recentAreas",
  connectChat: "goLive.connectChat",
  openOverlay: "goLive.openOverlay",
  startVoice: "goLive.startVoice",
  liveStartedAtMs: "live.startedAtMs",
  obsHost: "obs.host",
  obsPort: "obs.port",
  obsAutoPush: "obs.autoPush",
  obsAutoConnect: "obs.autoConnect",
  widgetPrefs: "overlay.widgets",
  overlayLocked: "overlay.locked",
  goalTarget: "room.goalTarget",
  shortcuts: "shortcuts",
} as const;

export const DEFAULT_OBS_HOST = "127.0.0.1";
export const DEFAULT_OBS_PORT = 4455;
