import { create } from "zustand";
import { getMelottsStatus, subscribeMelottsStatus, type MelottsStatus } from "../../services/melotts";

interface MelottsState {
  status: MelottsStatus;
  /** True while its settings are open, so it can be tried before it is chosen. */
  isOpenOnPage: boolean;
}

export const useMelottsStore = create<MelottsState>()(() => ({
  status: { state: "unavailable" },
  isOpenOnPage: false,
}));

/** Follows the backend's status until the returned function is called. */
export function watchMelotts(): () => void {
  let isStopped = false;
  let stopListening: (() => void) | null = null;
  const setStatus = (status: MelottsStatus) => {
    if (!isStopped) useMelottsStore.setState({ status });
  };
  // Subscribes first, so no change is lost between asking and listening.
  subscribeMelottsStatus(setStatus)
    .then(async (unlisten) => {
      if (isStopped) return unlisten();
      stopListening = unlisten;
      setStatus(await getMelottsStatus());
    })
    .catch(() => undefined);
  return () => {
    isStopped = true;
    stopListening?.();
  };
}

/** The voice files are here or on their way, so it can be chosen. */
export function canUseMelotts({ state }: MelottsStatus): boolean {
  return state !== "unavailable" && state !== "missing";
}

/** Waits while it is still starting. Resolves to whether it can speak now. */
export function whenMelottsStarted(): Promise<boolean> {
  const isStarting = ({ state }: MelottsStatus) => state === "starting" || state === "off";
  const { status } = useMelottsStore.getState();
  if (!isStarting(status)) return Promise.resolve(status.state === "running");
  return new Promise((resolve) => {
    const stopWatching = useMelottsStore.subscribe((next) => {
      if (isStarting(next.status) && next.isOpenOnPage) return;
      stopWatching();
      resolve(next.status.state === "running");
    });
  });
}
