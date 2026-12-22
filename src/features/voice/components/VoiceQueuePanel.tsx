import { useTranslation } from "react-i18next";
import { Panel } from "../../../components/Panel";
import { STALLED_ERROR } from "../engine/voiceEngine";
import { useErrorText } from "../hooks/useErrorText";
import { useVoiceStore } from "../store";
import styles from "./VoiceQueuePanel.module.css";

const VISIBLE_WAITING = 4;

export function VoiceQueuePanel() {
  const { t } = useTranslation("voice");
  const errorText = useErrorText();
  const { current, queue, isPaused, lastErrorCode } = useVoiceStore((state) => state.playback);
  const activeProvider = useVoiceStore((state) => state.settings.activeProvider);
  const isEmpty = !current && queue.length === 0;

  return (
    <Panel title={t("queue.title")} className={styles.panel}>
      {lastErrorCode === STALLED_ERROR && (
        <p className={styles.error} role="status">
          {t("queue.stalled")}
        </p>
      )}
      {lastErrorCode && lastErrorCode !== STALLED_ERROR && (
        <p className={styles.error} role="status">
          {t("queue.fallback", {
            provider: t(`providers.${activeProvider}.name`),
            reason: errorText(lastErrorCode),
          })}
        </p>
      )}
      {isEmpty && <p className={styles.empty}>{isPaused ? t("queue.paused") : t("queue.empty")}</p>}
      {!isEmpty && (
        <ol className={styles.list}>
          {current && (
            <li className={`${styles.row} ${styles.current}`}>
              <span className={styles.text}>{current.text}</span>
              <span className={styles.tag}>{isPaused ? t("queue.paused") : t("queue.reading")}</span>
            </li>
          )}
          {queue.slice(0, VISIBLE_WAITING).map((line) => (
            <li key={line.id} className={styles.row}>
              <span className={styles.text}>{line.text}</span>
              <span className={styles.tag}>{t("queue.waiting")}</span>
            </li>
          ))}
        </ol>
      )}
    </Panel>
  );
}
