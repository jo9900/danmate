import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { IconButton } from "../../components/IconButton";
import { useSceneStore } from "../../stores/sceneStore";
import styles from "./MixPanel.module.css";
import { SoundsTab } from "./SoundsTab";
import { SourcesTab } from "./SourcesTab";

export type MixTab = "sources" | "sounds";
const TABS: readonly MixTab[] = ["sources", "sounds"];

interface MixPanelProps {
  tab: MixTab;
  onSelectTab: (tab: MixTab) => void;
  onAddSource: () => void;
  onReplaceSource: (itemId: string) => void;
  onAddSound: () => void;
}

function UndoButtons() {
  const { t } = useTranslation("broadcast");
  const undo = useSceneStore((state) => state.undo);
  const redo = useSceneStore((state) => state.redo);
  const canUndo = useSceneStore((state) => state.past.length > 0);
  const canRedo = useSceneStore((state) => state.future.length > 0);
  return (
    <>
      <IconButton icon="undo" label={t("sources.undo")} disabled={!canUndo} onClick={undo} />
      <IconButton icon="redo" label={t("sources.redo")} disabled={!canRedo} onClick={redo} />
    </>
  );
}

/** Below the preview: what the audience sees, and what it hears. */
export function MixPanel({ tab, onSelectTab, onAddSource, onReplaceSource, onAddSound }: MixPanelProps) {
  const { t } = useTranslation("broadcast");
  return (
    <section className={styles.panel}>
      <div className={styles.head}>
        <div className={styles.tabs} role="tablist">
          {TABS.map((id) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={id === tab}
              className={styles.tab}
              onClick={() => onSelectTab(id)}
            >
              {t(`tabs.${id}`)}
            </button>
          ))}
        </div>
        {tab === "sources" && <UndoButtons />}
        <Button isSmall onClick={tab === "sources" ? onAddSource : onAddSound}>
          {t(tab === "sources" ? "sources.add" : "sounds.add")}
        </Button>
      </div>
      <div className={styles.body} role="tabpanel" aria-label={t(`tabs.${tab}`)}>
        {tab === "sounds" ? <SoundsTab /> : <SourcesTab onReplace={onReplaceSource} />}
      </div>
    </section>
  );
}
