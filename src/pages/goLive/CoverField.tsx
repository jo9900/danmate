import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import type { CoverInfo } from "../../services/bilibili";
import { useCoverStore } from "../../stores/coverStore";
import { useSessionStore } from "../../stores/sessionStore";
import { CoverDialog } from "./CoverDialog";
import styles from "./CoverField.module.css";

function ReviewState({ cover }: { cover: CoverInfo }) {
  const { t } = useTranslation("live");
  const { review, reason } = cover;
  const text = review === "rejected" && reason ? t("cover.review.rejectedWithReason", { reason }) : t(`cover.review.${review}`);
  return <span className={styles[review]}>{text}</span>;
}

/** The room's current cover, how its review went, and the way to replace it. */
export function CoverField() {
  const { t } = useTranslation("live");
  const uid = useSessionStore((state) => state.login.uid);
  const { cover, isLoading, hasLoadFailed, load } = useCoverStore();
  const [isOpen, setIsOpen] = useState(false);
  const close = useCallback(() => setIsOpen(false), []);

  useEffect(() => {
    void load();
  }, [load, uid]);

  const isSettled = cover?.review === "passed" && !cover.startBlocked && !hasLoadFailed;
  return (
    <div className={styles.field}>
      <span className={styles.label}>{t("cover.label")}</span>
      <div className={styles.row}>
        <div className={styles.thumbnail}>
          {cover?.url ? (
            // Bilibili's image host refuses requests that name an unknown page.
            <img src={cover.url} alt={t("cover.alt")} referrerPolicy="no-referrer" className={styles.image} />
          ) : (
            <span className={styles.none}>{t(cover ? "cover.none" : "cover.label")}</span>
          )}
        </div>
        <div className={styles.side}>
          <span className={styles.state} role="status">
            {isLoading && !cover && t("cover.loading")}
            {hasLoadFailed && t("cover.loadFailed")}
            {!hasLoadFailed && cover?.url && <ReviewState cover={cover} />}
          </span>
          <div className={styles.buttons}>
            <Button isSmall onClick={() => setIsOpen(true)}>
              {t("cover.change")}
            </Button>
            {!isSettled && (
              <Button isSmall disabled={isLoading} onClick={() => void load()}>
                {t("cover.refresh")}
              </Button>
            )}
          </div>
        </div>
      </div>
      {cover?.startBlocked !== undefined && (
        <span className={styles.rejected}>
          {cover.startBlocked
            ? t("cover.startBlockedWithReason", { reason: cover.startBlocked })
            : t("cover.startBlocked")}
        </span>
      )}
      {isOpen && <CoverDialog onClose={close} />}
    </div>
  );
}
