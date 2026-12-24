import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useBroadcastPreview } from "../../hooks/useBroadcastPreview";
import { useCurrentScene } from "../../hooks/useSceneEditor";
import { hasPicture, type SceneItem } from "../../utils/scenes";
import { ScenesBar } from "./ScenesBar";
import { StageFrames } from "./StageFrames";
import styles from "./PreviewPanel.module.css";

const isVisibleScreen = ({ isHidden, content }: SceneItem) =>
  !isHidden && content.kind === "capture" && content.choice.kind === "screen";

interface PreviewPanelProps {
  isEditing: boolean;
  onEdit: () => void;
  onAdd: () => void;
  onManageScenes: () => void;
}

/** Shows exactly what the audience gets, and lets its parts be moved around. */
export function PreviewPanel({ isEditing, onEdit, onAdd, onManageScenes }: PreviewPanelProps) {
  const { t } = useTranslation("broadcast");
  const canvasRef = useBroadcastPreview();
  const scene = useCurrentScene();

  return (
    <Panel title={t("picture.panel")} isFlush actions={<ScenesBar onManage={onManageScenes} />}>
      <div className={styles.stage}>
        <div className={styles.picture} data-picture>
          <canvas ref={canvasRef} className={styles.canvas} />
          <StageFrames showsOutlines={isEditing} onSelect={onEdit} />
          {scene && !hasPicture(scene) && (
            <div className={styles.empty}>
              <strong className={styles.emptyTitle}>{t("picture.emptyTitle")}</strong>
              <span>{t("picture.emptyText")}</span>
              <Button variant="primary" onClick={onAdd}>
                {t("picture.pick")}
              </Button>
            </div>
          )}
        </div>
      </div>
      {scene?.items.some(isVisibleScreen) && <p className={styles.privacy}>{t("picture.screenPrivacy")}</p>}
    </Panel>
  );
}
