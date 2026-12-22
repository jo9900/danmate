import { useTranslation } from "react-i18next";
import { useLiveStore } from "../../stores/liveStore";
import styles from "./ChatConnectionNotice.module.css";

const KNOWN_DETAILS = ["connectionLost", "authRejected", "gaveUp", "network", "rateLimited"];

/** Says why the chat connection is down and whether it is still being retried. */
export function ChatConnectionNotice() {
  const { t } = useTranslation("room");
  const connection = useLiveStore((state) => state.connection);
  if (connection.state !== "error" && connection.state !== "stopped") return null;

  const reason = KNOWN_DETAILS.includes(connection.detail ?? "") ? connection.detail : "other";
  return (
    <p className={styles.notice} role="status">
      <strong>{t(`connectionNotice.${connection.state}`)}</strong>
      <span>{t(`connectionNotice.reason.${reason}`)}</span>
    </p>
  );
}
