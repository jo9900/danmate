/** Keys of the non-secret settings kept in the settings store file. */
export const SETTING_KEYS = {
  goLiveTitle: "goLive.title",
  goLiveArea: "goLive.area",
  recentAreas: "goLive.recentAreas",
  connectChat: "goLive.connectChat",
  openOverlay: "goLive.openOverlay",
  startVoice: "goLive.startVoice",
  liveStartedAtMs: "live.startedAtMs",
  broadcastScenes: "broadcast.scenes",
  /** Whether scenes fade into each other. */
  broadcastFade: "broadcast.fade",
  /** From before there were scenes. Read once to make the first one. */
  broadcastPicture: "broadcast.picture",
  broadcastLayout: "broadcast.layout",
  broadcastSounds: "broadcast.sounds",
  broadcastQuality: "broadcast.quality",
  areRetiredValuesCleared: "retired.obsCleared",
  widgetPrefs: "overlay.widgets",
  overlayLocked: "overlay.locked",
  goalTarget: "room.goalTarget",
  shortcuts: "shortcuts",
} as const;
