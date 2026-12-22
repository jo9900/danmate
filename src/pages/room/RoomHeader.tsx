import { useTranslation } from "react-i18next";
import { useElapsed } from "../../hooks/useElapsed";
import { useSessionStore } from "../../stores/sessionStore";
import styles from "./RoomHeader.module.css";

/** Live state, elapsed time, and the stream's title and area. */
export function RoomHeader() {
  const { t } = useTranslation("room");
  const isLive = useSessionStore((state) => state.isLive);
  const room = useSessionStore((state) => state.room);
  const elapsed = useElapsed(useSessionStore((state) => state.liveStartedAtMs));

  if (!isLive) return <span className={styles.badge}>{t("offline")}</span>;

  return (
    <>
      <span className={`${styles.badge} ${styles.live}`}>{t("live")}</span>
      {elapsed && <span className={styles.elapsed}>{elapsed}</span>}
      {room && (
        <span className={styles.summary}>
          {room.title} · {room.parentAreaName} · {room.areaName}
        </span>
      )}
    </>
  );
}
