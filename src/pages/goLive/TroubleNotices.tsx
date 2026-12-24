import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { useTroubles } from "../../hooks/useTroubles";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { isSerious, type Trouble } from "../../utils/broadcast";
import styles from "./TroubleNotices.module.css";

const NEEDS_RESUME: readonly Trouble[] = ["notSending", "refused", "unreachable"];
const NEEDS_OTHER_PICTURE: readonly Trouble[] = ["pictureGone", "pictureFailed"];

interface TroubleNoticesProps {
  isBusy: boolean;
  onResume: () => void;
  onPick: () => void;
}

/** What the audience is missing right now, why, and the button that fixes it. */
export function TroubleNotices({ isBusy, onResume, onPick }: TroubleNoticesProps) {
  const { t } = useTranslation("broadcast");
  const troubles = useTroubles();
  const isOnProcessor = useBroadcastStore((state) => state.status?.encoder?.isHardware === false);
  if (isBusy) return null;
  return (
    <>
      {troubles.map((trouble) => (
        <div key={trouble} className={isSerious(trouble) ? `${styles.notice} ${styles.serious}` : styles.notice} role="alert">
          <span className={styles.text}>
            <strong>{t(`trouble.${trouble}.title`)}</strong>
            {t(`trouble.${trouble}.text`)}
          </span>
          {NEEDS_RESUME.includes(trouble) && (
            <Button isSmall onClick={onResume}>
              {t("trouble.resume")}
            </Button>
          )}
          {NEEDS_OTHER_PICTURE.includes(trouble) && (
            <Button isSmall onClick={onPick}>
              {t("trouble.pick")}
            </Button>
          )}
        </div>
      ))}
      {isOnProcessor && troubles.length === 0 && (
        <div className={styles.notice} role="status">
          <span className={styles.text}>{t("trouble.onProcessor")}</span>
        </div>
      )}
    </>
  );
}
