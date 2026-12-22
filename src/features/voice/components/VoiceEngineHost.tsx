import { useEffect } from "react";
import i18n from "../../../i18n";
import { subscribeLiveEvents } from "../../../services/liveEvents";
import { formatLine } from "../engine/formatLine";
import { createVoiceEngine } from "../engine/voiceEngine";
import { buildSpeakRequest, setActiveEngine, speaker } from "../runtime";
import { useVoiceStore } from "../store";
import { SYSTEM_PROVIDER } from "../types";

const NAMESPACE = "voice";

function startEngine(): () => void {
  const store = useVoiceStore;
  const engine = createVoiceEngine(
    {
      formatLine: (event) => formatLine(event, (key, values) => i18n.t(key, { ...values, ns: NAMESPACE })),
      speak(line, { forceSystemVoice }) {
        const { settings } = store.getState();
        const provider = forceSystemVoice ? SYSTEM_PROVIDER : settings.activeProvider;
        return speaker.speak(
          buildSpeakRequest({
            text: line.text,
            provider,
            config: settings.providers[provider],
            settings,
            fallBackToSystem: true,
          }),
        );
      },
      onChange: (snapshot) => store.getState().setPlayback(snapshot),
    },
    store.getState().settings.rules,
  );
  setActiveEngine(engine);

  const stopWatchingSettings = store.subscribe((state, previous) => {
    if (state.settings.rules !== previous.settings.rules) engine.setRules(state.settings.rules);
    if (state.settings.volume !== previous.settings.volume) speaker.setVolume(state.settings.volume);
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
  useEffect(() => {
    void useVoiceStore.getState().load();
    return startEngine();
  }, []);
  return null;
}
