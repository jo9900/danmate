import { useTranslation } from "react-i18next";
import controls from "./controls.module.css";
import styles from "./RecentVoices.module.css";

interface RecentVoicesProps {
  voices: readonly string[];
  /** The id in the voice field now; its entry is marked as the one in use. */
  current: string;
  onPick: (voice: string) => void;
  onForget: (voice: string) => void;
}

/** Voice ids that worked before, to put back with one click. Renders nothing while there are none. */
export function RecentVoices({ voices, current, onPick, onForget }: RecentVoicesProps) {
  const { t } = useTranslation("voice");
  if (voices.length === 0) return null;

  return (
    <div className={controls.field}>
      <span className={controls.label}>{t("recentVoices.title")}</span>
      <ul className={styles.list}>
        {voices.map((voice) => (
          <li key={voice} className={voice === current.trim() ? `${styles.item} ${styles.current}` : styles.item}>
            <button
              type="button"
              className={styles.pick}
              aria-pressed={voice === current.trim()}
              title={t("recentVoices.use", { voice })}
              onClick={() => onPick(voice)}
            >
              {voice}
            </button>
            <button
              type="button"
              className={styles.forget}
              aria-label={t("recentVoices.forget", { voice })}
              onClick={() => onForget(voice)}
            >
              <span aria-hidden="true">×</span>
            </button>
          </li>
        ))}
      </ul>
      <p className={controls.hint}>{t("recentVoices.hint")}</p>
    </div>
  );
}
