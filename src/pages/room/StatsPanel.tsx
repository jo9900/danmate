import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import { useLiveStore } from "../../stores/liveStore";
import type { SessionCounters } from "../../stores/liveReducer";
import { formatCount } from "../../utils/format";
import layout from "../../components/Layout.module.css";
import styles from "./StatsPanel.module.css";

const COUNTERS: readonly (keyof SessionCounters)[] = ["chat", "gifts", "superChats", "follows", "guards"];

/** Counters for the current session. */
export function StatsPanel() {
  const { t } = useTranslation("room");
  const counters = useLiveStore((state) => state.counters);
  return (
    <Panel title={t("stats.title")} className={layout.short}>
      <dl className={styles.grid}>
        {COUNTERS.map((counter) => (
          <div key={counter} className={styles.stat}>
            <dd className={styles.value}>{formatCount(counters[counter])}</dd>
            <dt className={styles.label}>{t(`stats.${counter}`)}</dt>
          </div>
        ))}
      </dl>
    </Panel>
  );
}
