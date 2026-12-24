import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useBroadcastPreview } from "../../hooks/useBroadcastPreview";
import { usePicture } from "../../hooks/useBroadcastChoices";
import { PREVIEW_HEIGHT, PREVIEW_WIDTH } from "../../services/broadcast";
import { WidgetFrames } from "./WidgetFrames";
import styles from "./PreviewPanel.module.css";

interface PreviewPanelProps {
  isEditingWidgets: boolean;
  onPick: () => void;
}

/** Shows exactly what the audience gets, and what it is taken from. */
export function PreviewPanel({ isEditingWidgets, onPick }: PreviewPanelProps) {
  const { t } = useTranslation("broadcast");
  const canvasRef = useBroadcastPreview();
  const [picture, , isLoaded] = usePicture();
  const isEmpty = isLoaded && picture === null;
  const source = picture?.kind === "window" ? picture.title : t("picture.wholeScreen");

  return (
    <Panel
      title={t("picture.panel")}
      isFlush
      actions={
        picture && (
          <>
            <span className={styles.source}>{source}</span>
            <Button isSmall onClick={onPick}>
              {t("picture.change")}
            </Button>
          </>
        )
      }
    >
      <div className={styles.stage}>
        <div className={styles.picture} data-picture>
          <canvas ref={canvasRef} className={styles.canvas} width={PREVIEW_WIDTH} height={PREVIEW_HEIGHT} />
          {isEditingWidgets && <WidgetFrames />}
          {isEmpty && !isEditingWidgets && (
            <div className={styles.empty}>
              <strong className={styles.emptyTitle}>{t("picture.emptyTitle")}</strong>
              <span>{t("picture.emptyText")}</span>
              <Button variant="primary" onClick={onPick}>
                {t("picture.pick")}
              </Button>
            </div>
          )}
        </div>
      </div>
      {picture?.kind === "screen" && <p className={styles.privacy}>{t("picture.screenPrivacy")}</p>}
    </Panel>
  );
}
