import { useEffect } from "react";
import { voiceActions } from "../features/voice";
import { registerShortcut, unregisterShortcut } from "../services/shortcuts";
import { useOverlayStore } from "../stores/overlayStore";
import { SHORTCUT_ACTIONS, useShortcutStore, type ShortcutAction } from "../stores/shortcutStore";
import { findShortcutConflicts } from "../utils/shortcut";
import { useShortcutBindings } from "./useShortcutBindings";

const HANDLERS: Record<ShortcutAction, () => void> = {
  toggleLock: () => useOverlayStore.getState().toggleLocked(),
  toggleOverlay: () => useOverlayStore.getState().toggleVisible(),
  togglePause: () => voiceActions.togglePause(),
  skipLine: () => voiceActions.skip(),
};

// Registering and unregistering run one after another, so a re-registration
// never overtakes the removal of the previous set.
let queue: Promise<void> = Promise.resolve();

/** Registers the system-wide shortcuts and keeps them in step with the saved bindings. */
export function useGlobalShortcuts(): void {
  const { bindings, isLoaded } = useShortcutBindings();
  const isCapturing = useShortcutStore((state) => state.isCapturing);

  useEffect(() => {
    if (!isLoaded || isCapturing) return;
    const conflicts = findShortcutConflicts(bindings);
    const actions = SHORTCUT_ACTIONS.filter((action) => !conflicts.includes(action));
    const registered: string[] = [];

    queue = queue.then(async () => {
      const failed: ShortcutAction[] = [];
      for (const action of actions) {
        try {
          await registerShortcut(bindings[action], HANDLERS[action]);
          registered.push(bindings[action]);
        } catch {
          failed.push(action);
        }
      }
      useShortcutStore.getState().setFailedActions(failed);
    });

    return () => {
      queue = queue.then(async () => {
        await Promise.allSettled(registered.map((shortcut) => unregisterShortcut(shortcut)));
      });
    };
  }, [bindings, isLoaded, isCapturing]);
}
