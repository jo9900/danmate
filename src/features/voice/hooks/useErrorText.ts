import { useCallback } from "react";
import { useTranslation } from "react-i18next";

const KNOWN_CODES = [
  "noKey",
  "authFailed",
  "quota",
  "rateLimited",
  "rejected",
  "notRunning",
  "tooSlow",
  "network",
  "unexpected",
  "playback",
  "noSystemVoice",
  "keychain",
  "keyRequired",
  "voiceMissing",
];

/** Maps a stable error code to translated text. */
export function useErrorText(): (code: string, detail?: string) => string {
  const { t } = useTranslation("voice");
  return useCallback(
    (code, detail) => {
      const message = t(`errors.${KNOWN_CODES.includes(code) ? code : "unexpected"}`);
      return detail ? t("errors.detail", { message, detail }) : message;
    },
    [t],
  );
}
