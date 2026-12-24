import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import styles from "./MixPanel.module.css";
import { SoundsTab } from "./SoundsTab";
import { WidgetsTab } from "./WidgetsTab";

export type MixTab = "sounds" | "widgets";
const TABS: readonly MixTab[] = ["sounds", "widgets"];

interface MixPanelProps {
  tab: MixTab;
  onSelectTab: (tab: MixTab) => void;
  onAddSound: () => void;
}

/** Below the preview: what the audience hears, and the widgets drawn into the picture. */
export function MixPanel({ tab, onSelectTab, onAddSound }: MixPanelProps) {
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
        {tab === "sounds" && (
          <Button isSmall onClick={onAddSound}>
            {t("sounds.add")}
          </Button>
        )}
      </div>
      <div className={styles.body} role="tabpanel" aria-label={t(`tabs.${tab}`)}>
        {tab === "sounds" ? <SoundsTab /> : <WidgetsTab />}
      </div>
    </section>
  );
}
