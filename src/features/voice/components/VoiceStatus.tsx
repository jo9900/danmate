import { useTranslation } from "react-i18next";
import { useVoiceStore } from "../store";
import styles from "./VoiceStatus.module.css";

/** Footer line of the read-aloud page: characters read this session and list sizes. */
export function VoiceStatus() {
  const { t, i18n } = useTranslation("voice");
  const charsRead = useVoiceStore((state) => state.playback.charsRead);
  const blockedCount = useVoiceStore((state) => state.settings.rules.blockedWords.length);
  const mutedCount = useVoiceStore((state) => state.settings.rules.mutedUsers.length);

  const items = [
    { label: t("status.charsRead"), value: t("status.charsReadValue", { count: charsRead.toLocaleString(i18n.language) }) },
    { label: t("status.blockedWords"), value: t("status.countValue", { count: blockedCount }) },
    { label: t("status.mutedUsers"), value: t("status.countValue", { count: mutedCount }) },
  ];

  return (
    <span className={styles.status}>
      {items.map((item) => (
        <span key={item.label}>
          {item.label} <strong className={styles.value}>{item.value}</strong>
        </span>
      ))}
    </span>
  );
}
