import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import { SettingRow } from "../../components/SettingRow";
import { Toggle } from "../../components/Toggle";
import { useGoal } from "../../hooks/useGoal";
import { formatCount } from "../../utils/format";
import type { WidgetPrefs, WidgetToggleKey } from "../../utils/widgetConfig";
import styles from "./WidgetsPanel.module.css";

interface WidgetRow {
  id: "chat" | "alerts" | "superChat" | "enter" | "goal" | "follow";
  toggle: WidgetToggleKey;
}

const WIDGET_ROWS: readonly WidgetRow[] = [
  { id: "chat", toggle: "showChat" },
  { id: "alerts", toggle: "showAlerts" },
  { id: "superChat", toggle: "showSuperChat" },
  { id: "enter", toggle: "showEnter" },
  { id: "goal", toggle: "showGoal" },
  { id: "follow", toggle: "showFollow" },
];

interface WidgetsPanelProps {
  prefs: WidgetPrefs;
  onChange: (patch: Partial<WidgetPrefs>) => void;
}

/** Which widgets the overlay window shows. */
export function WidgetsPanel({ prefs, onChange }: WidgetsPanelProps) {
  const { t } = useTranslation("overlay");
  const { target } = useGoal();

  const subText = (row: WidgetRow) => {
    if (row.id !== "goal") return t(`widgets.${row.id}.sub`);
    return target === null ? t("widgets.goal.subNone") : t("widgets.goal.sub", { target: formatCount(target) });
  };

  return (
    <Panel title={t("widgets.panel")} isFlush>
      <ul className={styles.list}>
        {WIDGET_ROWS.map((row) => {
          const title = t(`widgets.${row.id}.title`);
          return (
            <li key={row.id} className={styles.item}>
              <SettingRow title={title} sub={subText(row)}>
                <Toggle
                  aria-label={t("widgets.toggleLabel", { name: title })}
                  isOn={prefs[row.toggle]}
                  onChange={(isOn) => onChange({ [row.toggle]: isOn })}
                />
              </SettingRow>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
