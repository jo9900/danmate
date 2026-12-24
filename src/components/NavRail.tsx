import { useTranslation } from "react-i18next";
import { Icon, type IconName } from "./Icon";
import styles from "./NavRail.module.css";

export const PAGE_IDS = ["room", "goLive", "voice", "overlay", "about", "settings"] as const;
export type PageId = (typeof PAGE_IDS)[number];

const PRIMARY_PAGES: readonly PageId[] = ["room", "goLive", "voice", "overlay"];
const SECONDARY_PAGES: readonly PageId[] = ["about", "settings"];

interface NavRailProps {
  current: PageId;
  onSelect: (page: PageId) => void;
  /** The page that needs attention, marked with a dot. */
  alertPage?: PageId | null;
}

export function NavRail({ current, onSelect, alertPage }: NavRailProps) {
  const { t } = useTranslation();

  const renderItem = (page: PageId) => {
    const isCurrent = page === current;
    return (
      <button
        key={page}
        type="button"
        className={isCurrent ? `${styles.item} ${styles.current}` : styles.item}
        aria-current={isCurrent ? "page" : undefined}
        onClick={() => onSelect(page)}
      >
        <Icon name={page as IconName} />
        {page === alertPage && <span className={styles.alert} role="status" aria-label={t("nav.needsAttention")} />}
        <span className={styles.label}>{t(`nav.${page}`)}</span>
      </button>
    );
  };

  return (
    <nav className={styles.rail} aria-label={t("nav.label")}>
      <div className={styles.logo} aria-hidden="true">
        D
      </div>
      {PRIMARY_PAGES.map(renderItem)}
      <div className={styles.spacer} />
      {SECONDARY_PAGES.map(renderItem)}
    </nav>
  );
}
