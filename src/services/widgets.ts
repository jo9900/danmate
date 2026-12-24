import { invoke } from "@tauri-apps/api/core";
import type { LanguageCode } from "../i18n";

export interface WidgetGoal {
  label: string;
  current: number;
  target: number;
}

export interface WidgetConfig {
  language: LanguageCode;
  /** Background opacity, 0 to 100. */
  opacity: number;
  /** Pixels. */
  fontSize: number;
  showChat: boolean;
  showAlerts: boolean;
  showSuperChat: boolean;
  showGoal: boolean;
  showFollow: boolean;
  showEnter: boolean;
  goal: WidgetGoal | null;
}

export const setWidgetConfig = (config: WidgetConfig) => invoke<void>("widgets_set_config", { config });
