import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { useCurrentScene } from "../../hooks/useSceneEditor";
import { useTroubles } from "../../hooks/useTroubles";
import type { PartState } from "../../services/broadcast";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { isSerious, type Trouble } from "../../utils/broadcast";
import styles from "./TroubleNotices.module.css";

const NEEDS_RESUME: readonly Trouble[] = ["notSending", "refused", "unreachable"];
const LOST_STATES: Partial<Record<Trouble, PartState>> = { pictureGone: "gone", pictureFailed: "failed" };

interface TroubleNoticesProps {
  isBusy: boolean;
  onResume: () => void;
  /** Picks another window or screen for the item. */
  onReplace: (itemId: string) => void;
}

interface ReplaceButtonProps extends Pick<TroubleNoticesProps, "onReplace"> {
  itemId: string | undefined;
}

function ReplaceButton({ itemId, onReplace }: ReplaceButtonProps) {
  const { t } = useTranslation("broadcast");
  if (itemId === undefined) return null;
  return (
    <Button isSmall onClick={() => onReplace(itemId)}>
      {t("trouble.pick")}
    </Button>
  );
}

/** What the audience is missing right now, why, and the button that fixes it. */
export function TroubleNotices({ isBusy, onResume, onReplace }: TroubleNoticesProps) {
  const { t } = useTranslation("broadcast");
  const troubles = useTroubles();
  const parts = useBroadcastStore((state) => state.status?.parts);
  const items = useCurrentScene()?.items;
  const isOnProcessor = useBroadcastStore((state) => state.status?.encoder?.isHardware === false);
  if (isBusy) return null;

  const findLost = (trouble: Trouble) =>
    items?.find(({ id, content }) => {
      const state = parts?.find((part) => part.id === id)?.state;
      return content.kind === "capture" && state !== undefined && state === LOST_STATES[trouble];
    })?.id;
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
          <ReplaceButton itemId={findLost(trouble)} onReplace={onReplace} />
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
