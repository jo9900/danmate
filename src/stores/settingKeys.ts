/** Keys of the non-secret settings kept in the settings store file. */
export const SETTING_KEYS = {
  goLiveTitle: "goLive.title",
  goLiveArea: "goLive.area",
  recentAreas: "goLive.recentAreas",
  connectChat: "goLive.connectChat",
  openOverlay: "goLive.openOverlay",
  startVoice: "goLive.startVoice",
  liveStartedAtMs: "live.startedAtMs",
  broadcastPicture: "broadcast.picture",
  broadcastSounds: "broadcast.sounds",
  broadcastQuality: "broadcast.quality",
  broadcastLayout: "broadcast.layout",
  areRetiredValuesCleared: "retired.obsCleared",
  widgetPrefs: "overlay.widgets",
  overlayLocked: "overlay.locked",
  goalTarget: "room.goalTarget",
  shortcuts: "shortcuts",
} as const;
