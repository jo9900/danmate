import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import type { AreaGroup } from "../../services/bilibili";
import { flattenAreas, searchAreas, type AreaChoice } from "../../utils/areas";
import styles from "./AreaPicker.module.css";

interface AreaPickerProps {
  value: AreaChoice | null;
  groups: readonly AreaGroup[];
  recents: readonly AreaChoice[];
  isDisabled: boolean;
  onChoose: (area: AreaChoice) => void;
  /** Loads the area list again after it failed. */
  onRetry: () => void;
}

/** Two-level area choice: search across every group, recently used areas first. */
export function AreaPicker({ value, groups, recents, isDisabled, onChoose, onRetry }: AreaPickerProps) {
  const { t } = useTranslation("live");
  const [isOpen, setIsOpen] = useState(false);
  const [query, setQuery] = useState("");
  const areas = useMemo(() => flattenAreas(groups), [groups]);
  const results = useMemo(() => searchAreas(areas, query, recents), [areas, query, recents]);

  const choose = (area: AreaChoice) => {
    onChoose(area);
    setIsOpen(false);
    setQuery("");
  };

  return (
    <div className={styles.picker}>
      <span className={styles.label}>{t("area.label")}</span>
      <button
        type="button"
        className={styles.current}
        aria-expanded={isOpen}
        disabled={isDisabled}
        onClick={() => setIsOpen((open) => !open)}
      >
        <span className={value ? styles.value : styles.placeholder}>
          {value ? t("area.path", { parent: value.parentName, name: value.name }) : t("area.none")}
        </span>
        <span className={styles.change}>{t(isOpen ? "area.close" : "area.change")}</span>
      </button>

      {isOpen && !isDisabled && (
        <div className={styles.dropdown}>
          <input
            type="search"
            className={styles.search}
            autoFocus
            placeholder={t("area.search")}
            aria-label={t("area.search")}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          {areas.length === 0 && (
            <div className={styles.message}>
              <span>{t("area.loadFailed")}</span>
              <Button isSmall onClick={onRetry}>
                {t("area.retry")}
              </Button>
            </div>
          )}
          {areas.length > 0 && results.length === 0 && <div className={styles.message}>{t("area.noMatch")}</div>}
          <ul className={styles.options}>
            {results.map((area) => (
              <li key={area.id}>
                <button
                  type="button"
                  className={styles.option}
                  aria-current={area.id === value?.id ? "true" : undefined}
                  onClick={() => choose(area)}
                >
                  <span className={styles.parent}>{area.parentName}</span>
                  {area.name}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}

      {recents.length > 0 && !isDisabled && (
        <div className={styles.recents}>
          <span className={styles.label}>{t("area.recent")}</span>
          {recents.map((area) => (
            <button key={area.id} type="button" className={styles.chip} onClick={() => choose(area)}>
              {area.parentName} · {area.name}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
