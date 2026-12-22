import i18n, { type Resource } from "i18next";
import { initReactI18next } from "react-i18next";

export const LANGUAGES = [
  { code: "zh-CN", label: "简体中文" },
  { code: "zh-TW", label: "繁體中文" },
] as const;

export type LanguageCode = (typeof LANGUAGES)[number]["code"];

export const LANGUAGE_STORAGE_KEY = "danmate.language";
const DEFAULT_LANGUAGE: LanguageCode = "zh-CN";
const DEFAULT_NAMESPACE = "common";

// Every file at locales/<language>/<namespace>.json becomes a namespace.
const localeModules = import.meta.glob<Record<string, unknown>>("./locales/*/*.json", {
  eager: true,
  import: "default",
});

function buildResources(): Resource {
  const resources: Resource = {};
  for (const [path, content] of Object.entries(localeModules)) {
    const match = /\.\/locales\/([^/]+)\/([^/]+)\.json$/.exec(path);
    if (!match) continue;
    const [, language, namespace] = match;
    resources[language] = { ...resources[language], [namespace]: content };
  }
  return resources;
}

function isLanguageCode(value: string | null): value is LanguageCode {
  return LANGUAGES.some((language) => language.code === value);
}

function detectLanguage(): LanguageCode {
  const stored = localStorage.getItem(LANGUAGE_STORAGE_KEY);
  if (isLanguageCode(stored)) return stored;
  const isTraditional = /^zh-(TW|HK|MO|Hant)/i.test(navigator.language);
  return isTraditional ? "zh-TW" : DEFAULT_LANGUAGE;
}

void i18n.use(initReactI18next).init({
  resources: buildResources(),
  lng: detectLanguage(),
  fallbackLng: DEFAULT_LANGUAGE,
  defaultNS: DEFAULT_NAMESPACE,
  interpolation: { escapeValue: false },
});

export default i18n;
