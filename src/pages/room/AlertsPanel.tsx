import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import { useLiveStore } from "../../stores/liveStore";
import { describeEvent } from "../../utils/eventText";
import { formatClock } from "../../utils/format";
import styles from "./AlertsPanel.module.css";

/** Gifts, super chats, guard purchases and follows, newest first. */
export function AlertsPanel() {
  const { t } = useTranslation("room");
  const alerts = useLiveStore((state) => state.alerts);
  const newestFirst = useMemo(() => [...alerts].reverse(), [alerts]);

  if (newestFirst.length === 0) return <Panel title={t("alerts.title")} emptyText={t("alerts.empty")} />;

  return (
    <Panel title={t("alerts.title")} isFlush>
      <ul className={styles.list}>
        {newestFirst.map((alert) => (
          <li key={alert.id} className={styles.item}>
            <span className={styles.text}>{describeEvent(t, alert)}</span>
            <time className={styles.time}>{formatClock(alert.tsMs)}</time>
          </li>
        ))}
      </ul>
    </Panel>
  );
}
