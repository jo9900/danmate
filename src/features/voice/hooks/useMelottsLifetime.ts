import { useEffect } from "react";
import { setMelottsWanted } from "../../../services/melotts";
import { useMelottsStore, watchMelotts } from "../melottsStore";
import { useVoiceStore } from "../store";
import { MELOTTS_PROVIDER } from "../types";

/** Runs the local voice while it is the chosen one or its settings are open. Quitting the app ends it anyway. */
export function useMelottsLifetime(): void {
  const isLoaded = useVoiceStore((state) => state.isLoaded);
  const isChosen = useVoiceStore((state) => state.settings.activeProvider === MELOTTS_PROVIDER);
  const isOpenOnPage = useMelottsStore((state) => state.isOpenOnPage);
  const isWanted = isChosen || isOpenOnPage;

  useEffect(watchMelotts, []);
  useEffect(() => {
    if (isLoaded) void setMelottsWanted(isWanted).catch(() => undefined);
  }, [isLoaded, isWanted]);
}
