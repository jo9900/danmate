import { useEffect, useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { LanguageCode } from "../i18n";
import { setWidgetConfig, type WidgetConfig } from "../services/widgets";
import { buildWidgetConfig } from "../utils/widgetConfig";
import { useGoal } from "./useGoal";
import { useWidgetPrefs } from "./useWidgetPrefs";

/** Sends the widget config to the backend at startup and after every change. */
export function useWidgetConfigSync(): void {
  const { t, i18n } = useTranslation("room");
  const { prefs, isLoaded: arePrefsLoaded } = useWidgetPrefs();
  const { target, current, isLoaded: isGoalLoaded } = useGoal();
  const language = i18n.language as LanguageCode;
  const goalLabel = t("goal.widgetLabel");

  const serializedConfig = useMemo(() => {
    const goal = target === null ? null : { label: goalLabel, current, target };
    return JSON.stringify(buildWidgetConfig(prefs, language, goal));
  }, [prefs, language, goalLabel, current, target]);

  useEffect(() => {
    if (!arePrefsLoaded || !isGoalLoaded) return;
    void setWidgetConfig(JSON.parse(serializedConfig) as WidgetConfig).catch(() => undefined);
  }, [serializedConfig, arePrefsLoaded, isGoalLoaded]);
}
