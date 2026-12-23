# Architecture and module contracts

Tauri 2 app. Rust backend in `src-tauri/src`, React front end in `src`.
One event pipeline: every source publishes `LiveEvent` on `events::EventBus`
(`Arc<EventBus>` in Tauri state); the bus emits the Tauri event `live-event`
and feeds the local widget server.

All commands return `Result<T, CommandError>` unless noted, where
`CommandError` serializes as `{ "code": string, "detail"?: string }`.
Field names are camelCase on the wire.

## Shared (done)

- `events.rs` — `LiveEvent`, `TimedEvent`, `EventBus::{publish, subscribe}`
- `logs.rs` — `logs::{info, warn, error}(scope, message)`, `logs::register_secret(value)`; commands `log_write`, `logs_export(path)`
- `secrets.rs` — `secrets::{save, load, delete}(account, …)`; commands `secret_set/has/delete(account)` for `tts.<provider>` and `obs.password`
- `debug_emit_event(event)` — publishes a made-up event
- Front end: `types/liveEvent.ts`, `services/{liveEvents,secrets,logs,settings}.ts`, `hooks/useSetting.ts`
- i18n: one JSON file per namespace at `src/i18n/locales/<lang>/<namespace>.json`, used as `useTranslation("<namespace>")`

## A. Bilibili (`src-tauri/src/unofficial/`)

Error codes: `network`, `notLoggedIn`, `loginExpired`, `needFaceAuth` (detail = URL to show as QR), `areaNotAllowed`, `rateLimited`, `unexpected` (detail = server message).

- `room_info() -> RoomInfo { roomId, title, areaId, areaName, parentAreaId, parentAreaName, isLive, userName, followerCount }`
- `area_list() -> AreaGroup[] { id, name, areas: { id, name }[] }`
- `live_start(areaId: number, title: string) -> StreamInfo { server, key, titleError?: CommandError }` (the title is saved only when it changed; a refused title does not stop the start and comes back as `titleError`)
- `live_face_auth_done() -> boolean` — whether the face check asked for by the last refused `live_start` is finished. Bilibili asks for it with code 60024 or 60043; both come back as `needFaceAuth` with the address of Bilibili's own verification page as detail (the one in the answer, or the standard page for the account when the answer has none). The account owner completes it in the Bilibili phone app; nothing here replaces or skips it.
- `live_stop() -> void`
- `live_update_title(title: string) -> void`
- `danmaku_connect() -> void`, `danmaku_disconnect() -> void`, `danmaku_status() -> DanmakuStatus`
- Tauri event `danmaku-status` with `DanmakuStatus { state: "disconnected" | "connecting" | "connected" | "error" | "stopped", detail?: string }`
  `error` is retried with backoff; `stopped` is final until the next `danmaku_connect` (detail `loginExpired`, `notLoggedIn` or `gaveUp`). The backoff only resets after a connection lasted a minute, and eight failed attempts in a row end in `gaveUp`, so a broken setup cannot keep requesting Bilibili.

Device identity: answers from Bilibili may set device cookies (`buvid3`, `buvid4`, `b_nut`, `LIVE_BUVID`). `ApiClient` keeps them in the same keychain entry as the login and sends them back on every request; when no `buvid3` is known, one is asked for once (`room::ensure_device_id`). Without this every start looked like a new device. Logging out forgets them.

## B. Platform (`obs.rs`, `overlay.rs`, `widgets/`, static pages in `src-tauri/widgets/`)

Error codes: `obsUnreachable`, `obsAuthFailed`, `obsNotConnected`, `unexpected`.

- `obs_connect(host: string, port: number) -> ObsStatus` (password read from keychain account `obs.password`, may be absent)
- `obs_status() -> ObsStatus { connected, version?: string, streaming }`
- `obs_disconnect() -> void`
- `obs_push_stream(server: string, key: string, start: boolean) -> void`
- `obs_stop_stream() -> void`
- `widgets_info() -> WidgetsInfo { port, urls: { chat, alerts, goal, all } }`
  Each widget page holds one connection (`/stream`: config, overlay lock and live events). Browsers allow six per host, shared by all browser sources in OBS, so a page must never open a second one.
- `widgets_set_config(config: WidgetConfig) -> void`
  `WidgetConfig { language: "zh-CN" | "zh-TW", opacity: number (0–100, background), fontSize: number (px), showChat, showAlerts, showSuperChat, showGoal, showFollow, showEnter: boolean, goal: { label: string, current: number, target: number } | null }`
- Window places: `tauri-plugin-window-state` keeps position and size of the main window and the overlay between runs (not visibility) and restores them only when a connected display still shows that spot. The overlay's place is also written when it is hidden or locked.
- `overlay_show() -> void`, `overlay_hide() -> void`, `overlay_set_locked(locked: boolean) -> void`, `overlay_status() -> OverlayStatus { visible, locked }`
- Rust entry point for wiring: `platform_setup(app: &tauri::AppHandle, bus: Arc<EventBus>)`

## C. Read-aloud (`src-tauri/src/tts/`, `src/features/voice/`, `src/pages/VoicePage.tsx`)

Error codes: `noKey`, `authFailed`, `quota`, `network`, `unexpected`.

- `tts_synthesize(request: TtsRequest) -> raw audio bytes`
  `TtsRequest { provider: "minimax" | "azure" | "elevenlabs" | "openai", text, voice, model?: string, speed: number (1 = normal), site?: "cn" | "intl", groupId?: string, region?: string, baseUrl?: string }`
  The API key comes from keychain account `tts.<provider>`.
- `src/features/voice/index.ts` exports `VoiceEngineHost`, `VoiceQueuePanel`, `VoiceVolumePanel`, `voiceActions { togglePause, skip }`, `useVoiceSummary()`

## D. Screens (`src/pages/`, `src/stores/`, `src/services/{bilibili,obs,overlay,widgets}.ts`)

Live room, go live, overlay, settings, sponsor and about. Imports the voice
feature only through `src/features/voice/index.ts`.
