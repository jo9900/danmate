import { useTranslation } from "react-i18next";
import { useVoiceStore } from "../store";

interface VoiceSummary {
  isPaused: boolean;
  charsRead: number;
  providerLabel: string;
}

/** What the live room's status bar shows about read-aloud. */
export function useVoiceSummary(): VoiceSummary {
  const { t } = useTranslation("voice");
  const isPaused = useVoiceStore((state) => state.playback.isPaused);
  const charsRead = useVoiceStore((state) => state.playback.charsRead);
  const provider = useVoiceStore((state) => state.settings.activeProvider);
  const site = useVoiceStore((state) => state.settings.providers.minimax.site);

  const providerLabel = provider === "minimax" ? t(`providers.siteLabel.${site}`) : t(`providers.${provider}.name`);
  return { isPaused, charsRead, providerLabel };
}
