import { useEffect } from "react";
import dayjs from "dayjs";
import i18n from "../../../i18n";
import { subscribeLiveEvents } from "../../../services/liveEvents";
import { writeLog } from "../../../services/logs";
import { formatLine } from "../engine/formatLine";
import { createProviderHealth } from "../engine/providerHealth";
import { createVoiceEngine } from "../engine/voiceEngine";
import { buildSpeakRequest, setActiveEngine, speaker } from "../runtime";
import { useMelottsLifetime } from "../hooks/useMelottsLifetime";
import { useVoiceStore } from "../store";
import { SYSTEM_PROVIDER } from "../types";

const NAMESPACE = "voice";
const LOG_SCOPE = "voice";

function startEngine(): () => void {
  const store = useVoiceStore;
  const health = createProviderHealth();
  const engine = createVoiceEngine(
    {
      formatLine: (event, options) =>
        formatLine(event, (key, values) => i18n.t(key, { ...values, ns: NAMESPACE }), {
          ...options,
          templates: store.getState().settings.templates,
        }),
      speak(line, { forceSystemVoice }) {
        const { settings } = store.getState();
        const isKeyed = settings.activeProvider !== SYSTEM_PROVIDER;
        const isProviderSkipped = isKeyed && !forceSystemVoice && !health.isUsable(dayjs().valueOf());
        const provider = forceSystemVoice || isProviderSkipped ? SYSTEM_PROVIDER : settings.activeProvider;
        const handle = speaker.speak(
          buildSpeakRequest({
            text: line.text,
            provider,
            config: settings.providers[provider],
            settings,
            fallBackToSystem: true,
            kind: line.kind,
            segments: line.segments,
          }),
        );
        if (provider === SYSTEM_PROVIDER) {
          if (!isProviderSkipped) return handle;
          // Keeps the reason on screen while the system voice stands in for the provider.
          const skippedFor = health.lastErrorCode() ?? undefined;
          return { ...handle, done: handle.done.then((outcome) => ({ ...outcome, errorCode: outcome.errorCode ?? skippedFor })) };
        }
        void handle.done.then((outcome) => {
          const change = health.report(outcome.errorCode, dayjs().valueOf());
          // Says in the exported log why the system voice took over, without the text that was read.
          if (change.isBlocked) writeLog("warn", LOG_SCOPE, `${provider} not used until its settings change: ${outcome.errorCode}`);
          else if (change.pausedMs !== null) writeLog("warn", LOG_SCOPE, `${provider} skipped for ${change.pausedMs / 1000} s: ${outcome.errorCode}`);
        });
        return handle;
      },
      onChange: (snapshot) => store.getState().setPlayback(snapshot),
    },
    store.getState().settings.rules,
  );
  setActiveEngine(engine);

  const stopWatchingSettings = store.subscribe((state, previous) => {
    if (state.settings.rules !== previous.settings.rules) engine.setRules(state.settings.rules);
    if (state.settings.volume !== previous.settings.volume) speaker.setVolume(state.settings.volume);
    const isProviderChanged =
      state.settings.activeProvider !== previous.settings.activeProvider ||
      state.settings.providers !== previous.settings.providers ||
      state.hasKey !== previous.hasKey;
    if (isProviderChanged) health.reset();
  });

  let isStopped = false;
  let stopListening: (() => void) | null = null;
  // Outside the desktop app (plain browser preview) there is no event source to subscribe to.
  subscribeLiveEvents((event) => engine.handleEvent(event))
    .then((unlisten) => {
      if (isStopped) unlisten();
      else stopListening = unlisten;
    })
    .catch(() => undefined);

  return () => {
    isStopped = true;
    stopListening?.();
    stopWatchingSettings();
    setActiveEngine(null);
    engine.dispose();
  };
}

/** Mounted once at the app root. Turns live events into speech; renders nothing. */
export function VoiceEngineHost(): null {
  useMelottsLifetime();
  useEffect(() => {
    void useVoiceStore.getState().load();
    return startEngine();
  }, []);
  return null;
}
