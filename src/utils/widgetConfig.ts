import type { LanguageCode } from "../i18n";
import type { WidgetConfig, WidgetGoal } from "../services/widgets";

/** The part of the widget config the user edits on the overlay page. */
export interface WidgetPrefs {
  opacity: number;
  fontSize: number;
  showChat: boolean;
  showAlerts: boolean;
  showSuperChat: boolean;
  showGoal: boolean;
  showFollow: boolean;
  showEnter: boolean;
}

export type WidgetToggleKey = "showChat" | "showAlerts" | "showSuperChat" | "showGoal" | "showFollow" | "showEnter";

export const OPACITY_RANGE = { min: 0, max: 100 } as const;
export const FONT_SIZE_RANGE = { min: 12, max: 28 } as const;

export const DEFAULT_WIDGET_PREFS: WidgetPrefs = {
  opacity: 70,
  fontSize: 16,
  showChat: true,
  showAlerts: true,
  showSuperChat: true,
  showGoal: true,
  showFollow: false,
  showEnter: true,
};

function clamp(value: number, range: { min: number; max: number }): number {
  return Math.min(range.max, Math.max(range.min, Math.round(value)));
}

export function buildWidgetConfig(prefs: WidgetPrefs, language: LanguageCode, goal: WidgetGoal | null): WidgetConfig {
  return {
    language,
    opacity: clamp(prefs.opacity, OPACITY_RANGE),
    fontSize: clamp(prefs.fontSize, FONT_SIZE_RANGE),
    showChat: prefs.showChat,
    showAlerts: prefs.showAlerts,
    showSuperChat: prefs.showSuperChat,
    showGoal: prefs.showGoal,
    showFollow: prefs.showFollow,
    showEnter: prefs.showEnter,
    goal: goal && goal.target > 0 ? goal : null,
  };
}
