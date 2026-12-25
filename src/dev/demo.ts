// Development only. Loaded through a dynamic import that is compiled out of
// production builds (see main.tsx). Fills the stores with sample data so the
// populated screens can be reviewed in a plain browser.
import dayjs from "dayjs";
import demoCover from "../../docs/images/room.png";
import i18n from "../i18n";
import type { BroadcastStatus } from "../services/broadcast";
import { useBroadcastStore } from "../stores/broadcastStore";
import { useCoverStore } from "../stores/coverStore";
import { useLiveStore } from "../stores/liveStore";
import { useOverlayStore } from "../stores/overlayStore";
import { useSessionStore } from "../stores/sessionStore";
import { useSceneStore } from "../stores/sceneStore";
import { SETTING_KEYS } from "../stores/settingKeys";
import { useSettingsStore } from "../stores/settingsStore";
import type { LiveEvent, LiveEventInput } from "../types/liveEvent";
import type { SceneBook } from "../utils/scenes";
import demoData from "./demoData.json";

/** `?demo=` values other than these show the logged-in, live state. */
const OFFLINE_MODES = ["offline", "faceAuth"];
const LOGIN_MODE = "login";
const FACE_AUTH_MODE = "faceAuth";
const RISK_ACCEPTED_KEY = "danmate.goLive.riskAccepted";
const DEMO_ELAPSED_MINUTES = 72;
const EVENT_SPACING_SECONDS = 20;
const DEMO_GOAL_TARGET = 5000;

const doNothing = () => Promise.resolve();

function seedSettings(): void {
  const values: Record<string, unknown> = {
    [SETTING_KEYS.goalTarget]: DEMO_GOAL_TARGET,
    [SETTING_KEYS.recentAreas]: demoData.recentAreas,
    [SETTING_KEYS.openOverlay]: true,
    [SETTING_KEYS.broadcastSounds]: demoData.sounds,
  };
  const loaded = Object.fromEntries(Object.values(SETTING_KEYS).map((key) => [key, true]));
  useSettingsStore.setState({ values, loaded });
  useSceneStore.setState({ book: demoData.scenes as SceneBook });
}

function seedEvents(): void {
  const inputs = demoData.events as LiveEventInput[];
  const firstTsMs = dayjs().subtract(inputs.length * EVENT_SPACING_SECONDS, "second");
  inputs.forEach((input, index) => {
    const tsMs = firstTsMs.add(index * EVENT_SPACING_SECONDS, "second").valueOf();
    const event = { ...input, uid: index + 1, id: index + 1, tsMs } as LiveEvent;
    useLiveStore.getState().pushEvent(event);
  });
  useLiveStore.setState({ connection: { state: "connected" } });
}

function seedBroadcast(isLive: boolean): void {
  const { broadcast } = demoData;
  const status = { ...broadcast, encoder: isLive ? broadcast.encoder : null, outlet: isLive ? broadcast.outlet : null };
  useBroadcastStore.setState({
    isSupported: true,
    status: status as BroadcastStatus,
    quietIds: demoData.quietSoundIds,
    loadSupport: doNothing,
    refresh: doNothing,
  });
}

/** The QR step after the saved login stopped working. */
function seedExpiredLogin(): void {
  localStorage.setItem(RISK_ACCEPTED_KEY, "1");
  useSessionStore.setState({ isLoginExpired: true, refresh: doNothing });
}

function seedFaceAuth(): void {
  useSessionStore.setState({
    flowError: { code: "needFaceAuth", detail: "https://demo.invalid/face-verify?token=sample" },
  });
}

export function seedDemo(mode: string): void {
  const language = new URLSearchParams(window.location.search).get("lang");
  if (language) void i18n.changeLanguage(language);
  if (mode === LOGIN_MODE) return seedExpiredLogin();

  const isLive = !OFFLINE_MODES.includes(mode);
  seedSettings();
  useSessionStore.setState({
    login: { loggedIn: true, uid: "10086" },
    room: { ...demoData.room, isLive },
    isLive,
    liveStartedAtMs: isLive ? dayjs().subtract(DEMO_ELAPSED_MINUTES, "minute").valueOf() : null,
    isStartedHere: isLive,
    areaGroups: demoData.areaGroups,
    refresh: doNothing,
    refreshRoom: doNothing,
    loadAreas: doNothing,
  });
  seedBroadcast(isLive);
  useCoverStore.setState({ cover: { url: demoCover, review: "reviewing" }, load: doNothing });
  useOverlayStore.setState({ status: { visible: isLive, locked: false }, refresh: doNothing });
  if (isLive) seedEvents();
  if (mode === FACE_AUTH_MODE) seedFaceAuth();
}
