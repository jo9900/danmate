import { useCallback, useMemo } from "react";
import { SETTING_KEYS } from "../stores/settingKeys";
import { DEFAULT_WIDGET_PREFS, type WidgetPrefs } from "../utils/widgetConfig";
import { useSetting } from "./useSetting";

interface UseWidgetPrefsResult {
  prefs: WidgetPrefs;
  isLoaded: boolean;
  change: (patch: Partial<WidgetPrefs>) => void;
}

export function useWidgetPrefs(): UseWidgetPrefsResult {
  const [stored, setStored, isLoaded] = useSetting<Partial<WidgetPrefs>>(SETTING_KEYS.widgetPrefs, DEFAULT_WIDGET_PREFS);
  const prefs = useMemo(() => ({ ...DEFAULT_WIDGET_PREFS, ...stored }), [stored]);
  const change = useCallback((patch: Partial<WidgetPrefs>) => setStored({ ...prefs, ...patch }), [prefs, setStored]);
  return { prefs, isLoaded, change };
}
