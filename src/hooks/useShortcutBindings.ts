import { useCallback, useMemo } from "react";
import { SETTING_KEYS } from "../stores/settingKeys";
import { DEFAULT_SHORTCUTS, type ShortcutAction, type ShortcutBindings } from "../stores/shortcutStore";
import { useSetting } from "./useSetting";

interface UseShortcutBindingsResult {
  bindings: ShortcutBindings;
  isLoaded: boolean;
  rebind: (action: ShortcutAction, shortcut: string) => void;
  resetAll: () => void;
}

export function useShortcutBindings(): UseShortcutBindingsResult {
  const [stored, setStored, isLoaded] = useSetting<Partial<ShortcutBindings>>(SETTING_KEYS.shortcuts, DEFAULT_SHORTCUTS);
  const bindings = useMemo(() => ({ ...DEFAULT_SHORTCUTS, ...stored }), [stored]);
  const rebind = useCallback(
    (action: ShortcutAction, shortcut: string) => setStored({ ...bindings, [action]: shortcut }),
    [bindings, setStored],
  );
  const resetAll = useCallback(() => setStored(DEFAULT_SHORTCUTS), [setStored]);
  return { bindings, isLoaded, rebind, resetAll };
}
