import type { LiveEventKind } from "../../types/liveEvent";
import type { KeyedProviderId, MinimaxSite, Pronunciation, TtsProviderId } from "../../services/tts";
import { sanitizeRecentVoices, type RecentVoice } from "./recentVoices";

export const SYSTEM_PROVIDER = "system";
export const MELOTTS_PROVIDER = "melotts";
export type ProviderId = TtsProviderId | typeof SYSTEM_PROVIDER;

export const PROVIDER_IDS: readonly ProviderId[] = [
  "minimax",
  "azure",
  "elevenlabs",
  "openai",
  MELOTTS_PROVIDER,
  SYSTEM_PROVIDER,
];
export const KEYED_PROVIDER_IDS: readonly KeyedProviderId[] = ["minimax", "azure", "elevenlabs", "openai"];

export function isKeyedProvider(provider: ProviderId): provider is KeyedProviderId {
  return KEYED_PROVIDER_IDS.some((id) => id === provider);
}

export const secretAccount = (provider: KeyedProviderId) => `tts.${provider}`;

/** One shape for every provider; each provider only uses the fields its form shows. */
export interface ProviderConfig {
  voice: string;
  speed: number;
  model: string;
  site: MinimaxSite;
  groupId: string;
  region: string;
  baseUrl: string;
  /** MiniMax: emotion for every line; "" lets the model choose. */
  emotion: string;
  /** MiniMax: emotion for gifts and guard purchases; "" uses `emotion`. */
  cheerEmotion: string;
  /** MiniMax: -12 to 12. */
  pitch: number;
  /** MiniMax voice colouring, each -100 to 100. */
  modifyPitch: number;
  modifyIntensity: number;
  modifyTimbre: number;
  /** MiniMax: "" applies no effect. */
  soundEffect: string;
  /** MiniMax: how to say certain words. */
  pronunciations: Pronunciation[];
}

/** The sentences a streamer can rewrite. */
export const TEMPLATE_KINDS = ["gift", "guard", "follow"] as const;
export type TemplateKind = (typeof TEMPLATE_KINDS)[number];
/** A missing or blank entry means the built-in sentence. */
export type TemplateOverrides = Partial<Record<TemplateKind, string>>;

export interface ReadRules {
  kinds: Record<LiveEventKind, boolean>;
  /** Say who sent a chat line; when off, only the text is read. */
  readChatNames: boolean;
  /** Skip chat that is only emoji or punctuation, and the same text repeated by one user. */
  skipNoise: boolean;
  /** Chat longer than this many characters is not read. */
  maxLength: number;
  /** When on, at most `queueLimit` lines wait; otherwise `HARD_QUEUE_LIMIT`. */
  limitQueue: boolean;
  queueLimit: number;
  blockedWords: string[];
  mutedUsers: string[];
  capChars: boolean;
  /** Characters per session after which reading switches to the system voice. */
  charCap: number;
}

export interface VoiceSettings {
  activeProvider: ProviderId;
  providers: Record<ProviderId, ProviderConfig>;
  rules: ReadRules;
  /** 0–100 */
  volume: number;
  /** Sentences the streamer rewrote, by kind. */
  templates: TemplateOverrides;
  /** Voice ids that were saved or previewed successfully, newest first, per provider. Never keys. */
  recentVoices: Record<KeyedProviderId, RecentVoice[]>;
}

export const HARD_QUEUE_LIMIT = 30;
export const MAX_TEMPLATE_LENGTH = 120;

const BASE_CONFIG: ProviderConfig = {
  voice: "",
  speed: 1,
  model: "",
  site: "cn",
  groupId: "",
  region: "",
  baseUrl: "",
  emotion: "",
  cheerEmotion: "",
  pitch: 0,
  modifyPitch: 0,
  modifyIntensity: 0,
  modifyTimbre: 0,
  soundEffect: "",
  pronunciations: [],
};

export const DEFAULT_RULES: ReadRules = {
  kinds: { chat: true, gift: true, superChat: true, guard: true, enter: false, follow: true },
  readChatNames: true,
  skipNoise: true,
  maxLength: 40,
  limitQueue: true,
  queueLimit: 5,
  blockedWords: [],
  mutedUsers: [],
  capChars: false,
  charCap: 20000,
};

export const DEFAULT_SETTINGS: VoiceSettings = {
  activeProvider: SYSTEM_PROVIDER,
  providers: {
    minimax: { ...BASE_CONFIG, model: "speech-2.8-turbo", voice: "male-qn-qingse" },
    azure: { ...BASE_CONFIG, region: "eastasia", voice: "zh-CN-YunxiNeural" },
    elevenlabs: { ...BASE_CONFIG, model: "eleven_multilingual_v2" },
    openai: { ...BASE_CONFIG, baseUrl: "https://api.openai.com/v1", model: "gpt-4o-mini-tts", voice: "alloy" },
    melotts: BASE_CONFIG,
    system: BASE_CONFIG,
  },
  rules: DEFAULT_RULES,
  volume: 80,
  templates: {},
  recentVoices: { minimax: [], azure: [], elevenlabs: [], openai: [] },
};

function sanitizeTemplates(stored: unknown): TemplateOverrides {
  if (typeof stored !== "object" || stored === null) return {};
  const templates: TemplateOverrides = {};
  for (const kind of TEMPLATE_KINDS) {
    const value = (stored as Record<string, unknown>)[kind];
    if (typeof value === "string" && value.trim() !== "") templates[kind] = value.slice(0, MAX_TEMPLATE_LENGTH);
  }
  return templates;
}

function sanitizePronunciations(stored: unknown): Pronunciation[] {
  if (!Array.isArray(stored)) return [];
  return stored
    .filter((item): item is Pronunciation => typeof item?.word === "string" && typeof item?.reading === "string")
    .map((item) => ({ word: item.word, reading: item.reading }));
}

/** Fills in anything a stored (possibly older) settings object is missing. */
export function mergeSettings(stored: Partial<VoiceSettings> | null | undefined): VoiceSettings {
  if (!stored) return DEFAULT_SETTINGS;
  const providers = { ...DEFAULT_SETTINGS.providers };
  for (const id of PROVIDER_IDS) {
    providers[id] = { ...DEFAULT_SETTINGS.providers[id], ...stored.providers?.[id] };
    providers[id].pronunciations = sanitizePronunciations(stored.providers?.[id]?.pronunciations);
  }
  const activeProvider = PROVIDER_IDS.find((id) => id === stored.activeProvider) ?? DEFAULT_SETTINGS.activeProvider;
  return {
    activeProvider,
    providers,
    rules: {
      ...DEFAULT_RULES,
      ...stored.rules,
      kinds: { ...DEFAULT_RULES.kinds, ...stored.rules?.kinds },
    },
    volume: typeof stored.volume === "number" ? stored.volume : DEFAULT_SETTINGS.volume,
    templates: sanitizeTemplates(stored.templates),
    recentVoices: {
      minimax: sanitizeRecentVoices(stored.recentVoices?.minimax),
      azure: sanitizeRecentVoices(stored.recentVoices?.azure),
      elevenlabs: sanitizeRecentVoices(stored.recentVoices?.elevenlabs),
      openai: sanitizeRecentVoices(stored.recentVoices?.openai),
    },
  };
}
