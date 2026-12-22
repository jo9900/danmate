import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { LANGUAGE_STORAGE_KEY, type LanguageCode } from "../i18n";

interface UseLanguageResult {
  language: string;
  setLanguage: (code: LanguageCode) => void;
}

export function useLanguage(): UseLanguageResult {
  const { i18n } = useTranslation();

  const setLanguage = useCallback(
    (code: LanguageCode) => {
      localStorage.setItem(LANGUAGE_STORAGE_KEY, code);
      document.documentElement.lang = code;
      void i18n.changeLanguage(code);
    },
    [i18n],
  );

  return { language: i18n.language, setLanguage };
}
