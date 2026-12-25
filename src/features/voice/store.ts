import { create } from "zustand";
import { deleteSecret, hasSecret, setSecret } from "../../services/secrets";
import { readSetting, writeSetting } from "../../services/settings";
import type { KeyedProviderId } from "../../services/tts";
import { EMPTY_SNAPSHOT, type EngineSnapshot } from "./engine/voiceEngine";
import { forgetVoice, noteVoice, rememberVoice } from "./recentVoices";
import {
  DEFAULT_SETTINGS,
  KEYED_PROVIDER_IDS,
  SYSTEM_PROVIDER,
  mergeSettings,
  secretAccount,
  type ProviderConfig,
  type ProviderId,
  type ReadRules,
  type TemplateKind,
  type VoiceSettings,
} from "./types";

const SETTINGS_KEY = "voice";

type KeyStatus = Record<KeyedProviderId, boolean>;

interface VoiceState {
  settings: VoiceSettings;
  isLoaded: boolean;
  /** Which providers have an API key in the keychain. The keys themselves never reach the UI. */
  hasKey: KeyStatus;
  playback: EngineSnapshot;
  load(): Promise<void>;
  setRules(rules: ReadRules): void;
  setVolume(volume: number): void;
  /** Replaces the sentence for one kind of event; blank goes back to the built-in one. */
  setTemplate(kind: TemplateKind, template: string): void;
  /** Stores the provider's form values and makes it the one in use. */
  activateProvider(provider: ProviderId, config: ProviderConfig): void;
  /** Adds a voice id that just worked to the provider's recent list. */
  rememberVoice(provider: KeyedProviderId, voice: string): void;
  forgetVoice(provider: KeyedProviderId, voice: string): void;
  /** Sets the user's own name for a remembered voice id; blank clears it. */
  noteVoice(provider: KeyedProviderId, voice: string, note: string): void;
  saveKey(provider: KeyedProviderId, value: string): Promise<void>;
  removeKey(provider: KeyedProviderId): Promise<void>;
  setPlayback(playback: EngineSnapshot): void;
}

const NO_KEYS: KeyStatus = { minimax: false, azure: false, elevenlabs: false, openai: false };

let loading: Promise<void> | null = null;

function persist(settings: VoiceSettings): void {
  void writeSetting(SETTINGS_KEY, settings).catch(() => undefined);
}

async function readKeyStatus(): Promise<KeyStatus> {
  const entries = await Promise.all(
    KEYED_PROVIDER_IDS.map(async (provider) => {
      const isSet = await hasSecret(secretAccount(provider)).catch(() => false);
      return [provider, isSet] as const;
    }),
  );
  return { ...NO_KEYS, ...Object.fromEntries(entries) };
}

export const useVoiceStore = create<VoiceState>()((set, get) => {
  const updateSettings = (patch: Partial<VoiceSettings>) => {
    const settings = { ...get().settings, ...patch };
    set({ settings });
    persist(settings);
  };

  return {
    settings: DEFAULT_SETTINGS,
    isLoaded: false,
    hasKey: NO_KEYS,
    playback: EMPTY_SNAPSHOT,

    load() {
      loading ??= (async () => {
        const [stored, hasKey] = await Promise.all([
          readSetting<Partial<VoiceSettings> | null>(SETTINGS_KEY, null).catch(() => null),
          readKeyStatus(),
        ]);
        set({ settings: mergeSettings(stored), hasKey, isLoaded: true });
      })();
      return loading;
    },

    setRules: (rules) => updateSettings({ rules }),
    setVolume: (volume) => updateSettings({ volume }),
    setTemplate(kind, template) {
      const templates = { ...get().settings.templates };
      if (template.trim() === "") delete templates[kind];
      else templates[kind] = template;
      updateSettings({ templates });
    },

    activateProvider(provider, config) {
      const providers = { ...get().settings.providers, [provider]: config };
      updateSettings({ providers, activeProvider: provider });
    },

    rememberVoice(provider, voice) {
      const { recentVoices } = get().settings;
      updateSettings({ recentVoices: { ...recentVoices, [provider]: rememberVoice(recentVoices[provider], voice) } });
    },

    forgetVoice(provider, voice) {
      const { recentVoices } = get().settings;
      updateSettings({ recentVoices: { ...recentVoices, [provider]: forgetVoice(recentVoices[provider], voice) } });
    },

    noteVoice(provider, voice, note) {
      const { recentVoices } = get().settings;
      updateSettings({ recentVoices: { ...recentVoices, [provider]: noteVoice(recentVoices[provider], voice, note) } });
    },

    async saveKey(provider, value) {
      await setSecret(secretAccount(provider), value.trim());
      set({ hasKey: { ...get().hasKey, [provider]: true } });
    },

    async removeKey(provider) {
      await deleteSecret(secretAccount(provider));
      set({ hasKey: { ...get().hasKey, [provider]: false } });
      if (get().settings.activeProvider === provider) updateSettings({ activeProvider: SYSTEM_PROVIDER });
    },

    setPlayback: (playback) => set({ playback }),
  };
});
