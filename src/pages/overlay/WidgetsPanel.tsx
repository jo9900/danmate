import { useTranslation } from "react-i18next";
import { CopyButton } from "../../components/CopyButton";
import { Panel } from "../../components/Panel";
import { SettingRow } from "../../components/SettingRow";
import { Toggle } from "../../components/Toggle";
import { useGoal } from "../../hooks/useGoal";
import type { WidgetUrls } from "../../services/widgets";
import { formatCount } from "../../utils/format";
import type { WidgetPrefs, WidgetToggleKey } from "../../utils/widgetConfig";
import styles from "./WidgetsPanel.module.css";

interface WidgetRow {
  id: "chat" | "alerts" | "superChat" | "enter" | "goal" | "follow";
  toggle: WidgetToggleKey;
  /** The address to add in OBS; null for widgets shown inside another widget's page. */
  url: keyof WidgetUrls | null;
}

const WIDGET_ROWS: readonly WidgetRow[] = [
  { id: "chat", toggle: "showChat", url: "chat" },
  { id: "alerts", toggle: "showAlerts", url: "alerts" },
  { id: "superChat", toggle: "showSuperChat", url: null },
  { id: "enter", toggle: "showEnter", url: null },
  { id: "goal", toggle: "showGoal", url: "goal" },
  { id: "follow", toggle: "showFollow", url: null },
];

interface WidgetsPanelProps {
  prefs: WidgetPrefs;
  urls: WidgetUrls | null;
  onChange: (patch: Partial<WidgetPrefs>) => void;
}

/** Which widgets are shown, and the address of each for an OBS browser source. */
export function WidgetsPanel({ prefs, urls, onChange }: WidgetsPanelProps) {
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
                {row.url && <CopyButton isSmall text={urls ? urls[row.url] : null} label={t("widgets.copyUrl")} />}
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
