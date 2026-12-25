import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { useFaceAuthWatch } from "../../hooks/useFaceAuthWatch";
import { useQrImage } from "../../hooks/useQrImage";
import { useSessionStore } from "../../stores/sessionStore";
import styles from "./FaceAuthNotice.module.css";

interface FaceAuthNoticeProps {
  /** Verification address returned by Bilibili; null when it sent none. */
  url: string | null;
  /** Asks Bilibili to start again right away. It is refused while the check is not done. */
  onRetry: () => void;
}

/**
 * Bilibili wants a face check before this account may go live. Nothing is live yet: the stream starts by itself once
 * the check is confirmed, and closing this ends the waiting.
 */
export function FaceAuthNotice({ url, onRetry }: FaceAuthNoticeProps) {
  const { t } = useTranslation("live");
  const qrImage = useQrImage(url);
  const setFlowResult = useSessionStore((state) => state.setFlowResult);
  const isWatching = useFaceAuthWatch(url !== null, onRetry);

  return (
    <div className={styles.notice} role="alert">
      <div className={styles.qr}>{qrImage && <img src={qrImage} alt={t("faceAuth.qrAlt")} className={styles.image} />}</div>
      <div className={styles.text}>
        <strong className={styles.title}>{t("faceAuth.title")}</strong>
        <ol className={styles.steps}>
          <li>{t("faceAuth.step1")}</li>
          <li>{t("faceAuth.step2")}</li>
        </ol>
        {!url && <span>{t("faceAuth.noLink")}</span>}
        {url && <span role="status">{t(isWatching ? "faceAuth.watching" : "faceAuth.notWatching")}</span>}
        <div className={styles.buttons}>
          {!isWatching && (
            <Button isSmall onClick={onRetry}>
              {t("faceAuth.retry")}
            </Button>
          )}
          <Button isSmall onClick={() => setFlowResult(null, [])}>
            {t("faceAuth.dismiss")}
          </Button>
          {isWatching && (
            <span className={styles.stuck}>
              {t("faceAuth.stuck")}
              <button type="button" className={styles.retry} onClick={onRetry}>
                {t("faceAuth.retry")}
              </button>
            </span>
          )}
        </div>
      </div>
    </div>
  );
}
