import { useTranslation } from "react-i18next";
import { useSounds } from "../../hooks/useBroadcastChoices";
import { findRepeatRisk } from "../../utils/broadcast";
import { SoundRow } from "./SoundRow";
import styles from "./MixPanel.module.css";

/** The sounds the audience hears. */
export function SoundsTab() {
  const { t } = useTranslation("broadcast");
  const { sounds, isLoaded, change, remove } = useSounds();
  const risk = findRepeatRisk(sounds);

  if (isLoaded && sounds.length === 0) {
    return (
      <p className={styles.empty}>
        <strong>{t("sounds.emptyTitle")}</strong>
        {t("sounds.emptyText")}
      </p>
    );
  }
  return (
    <>
      {risk && (
        <p className={styles.warning} role="status">
          {t(`sounds.repeat.${risk.kind}`, { name: risk.label })}
        </p>
      )}
      <ul className={styles.list}>
        {sounds.map((sound) => (
          <SoundRow
            key={sound.id}
            sound={sound}
            onChange={(patch) => change(sound.id, patch)}
            onRemove={() => remove(sound.id)}
          />
        ))}
      </ul>
    </>
  );
}
