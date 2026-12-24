import { useEffect, useState } from "react";
import { getBroadcastSources, type BroadcastSources } from "../services/broadcast";

const REFRESH_MS = 2000;

/** Windows, screens, programs and sound devices, looked up again while the list is open. */
export function useSources(): BroadcastSources | null {
  const [sources, setSources] = useState<BroadcastSources | null>(null);

  useEffect(() => {
    let isGone = false;
    let timer: number | undefined;
    const load = async () => {
      const found = await getBroadcastSources().catch(() => null);
      if (isGone) return;
      if (found) setSources(found);
      timer = window.setTimeout(() => void load(), REFRESH_MS);
    };
    void load();
    return () => {
      isGone = true;
      window.clearTimeout(timer);
    };
  }, []);

  return sources;
}
