import { memo } from "react";
import { useTranslation } from "react-i18next";
import type { LiveEvent } from "../../types/liveEvent";
import { describeEvent } from "../../utils/eventText";
import styles from "./ChatRow.module.css";

const ACCENT_KINDS: readonly LiveEvent["kind"][] = ["gift", "guard"];

interface ChatRowProps {
  event: LiveEvent;
}

export const ChatRow = memo(function ChatRow({ event }: ChatRowProps) {
  const { t } = useTranslation("room");

  if (event.kind === "chat") {
    return (
      <div className={styles.row}>
        <span className={styles.user}>{event.user}</span>
        <span className={styles.text}>{event.text}</span>
      </div>
    );
  }

  if (event.kind === "superChat") {
    return (
      <div className={styles.superChat}>
        <span className={styles.superChatHead}>{describeEvent(t, event)}</span>
        <span className={styles.superChatText}>{event.text}</span>
      </div>
    );
  }

  const className = ACCENT_KINDS.includes(event.kind) ? `${styles.row} ${styles.accent}` : `${styles.row} ${styles.quiet}`;
  return <div className={className}>{describeEvent(t, event)}</div>;
});
