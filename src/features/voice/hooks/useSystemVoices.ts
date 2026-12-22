import { useEffect, useState } from "react";
import { getSynthesis } from "../playback/systemVoice";

/** Voices installed on this computer. The list can arrive after the first render. */
export function useSystemVoices(): SpeechSynthesisVoice[] {
  const [voices, setVoices] = useState<SpeechSynthesisVoice[]>(() => getSynthesis()?.getVoices() ?? []);

  useEffect(() => {
    const synthesis = getSynthesis();
    if (!synthesis) return;
    const refresh = () => setVoices(synthesis.getVoices());
    refresh();
    synthesis.addEventListener("voiceschanged", refresh);
    return () => synthesis.removeEventListener("voiceschanged", refresh);
  }, []);

  return voices;
}
