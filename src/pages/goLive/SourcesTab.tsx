import { useTranslation } from "react-i18next";
import { useCurrentScene } from "../../hooks/useSceneEditor";
import { SourceRow } from "./SourceRow";
import { SourceSettings } from "./SourceSettings";
import styles from "./SourcesTab.module.css";

interface SourcesTabProps {
  onReplace: (itemId: string) => void;
}

/** Everything in the scene, the one in front first, and the settings of the selected one. */
export function SourcesTab({ onReplace }: SourcesTabProps) {
  const { t } = useTranslation("broadcast");
  const items = useCurrentScene()?.items.toReversed() ?? [];
  return (
    <div className={styles.columns}>
      <ul className={styles.list} aria-label={t("tabs.sources")}>
        {items.length === 0 && <li className={styles.empty}>{t("sources.empty")}</li>}
        {items.map((item, index) => (
          <SourceRow key={item.id} item={item} isFront={index === 0} isBack={index === items.length - 1} />
        ))}
      </ul>
      <div className={styles.settings}>
        <SourceSettings onReplace={onReplace} />
      </div>
    </div>
  );
}
