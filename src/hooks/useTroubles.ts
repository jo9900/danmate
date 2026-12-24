import { useShallow } from "zustand/react/shallow";
import { useBroadcastStore } from "../stores/broadcastStore";
import { useSessionStore } from "../stores/sessionStore";
import { findTroubles, type Trouble } from "../utils/broadcast";
import { useQuality } from "./useBroadcastChoices";

/** What is wrong with the broadcast right now; empty where broadcasting is not possible at all. */
export function useTroubles(): Trouble[] {
  const isLive = useSessionStore((state) => state.isLive);
  const [quality] = useQuality();
  return useBroadcastStore(
    useShallow((state) => (state.isSupported ? findTroubles(state.status, isLive, quality.videoKbps) : [])),
  );
}
