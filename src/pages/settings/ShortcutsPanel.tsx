import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useShortcutBindings } from "../../hooks/useShortcutBindings";
import { SHORTCUT_ACTIONS, useShortcutStore } from "../../stores/shortcutStore";
import { findShortcutConflicts } from "../../utils/shortcut";
import { ShortcutRow, type ShortcutProblem } from "./ShortcutRow";
import styles from "./ShortcutsPanel.module.css";

/** System-wide shortcuts; each can be rebound by pressing a new combination. */
export function ShortcutsPanel() {
  const { t } = useTranslation("settings");
  const { bindings, rebind, resetAll } = useShortcutBindings();
  const failedActions = useShortcutStore((state) => state.failedActions);
  const conflicts = findShortcutConflicts(bindings);

  const problemOf = (action: (typeof SHORTCUT_ACTIONS)[number]): ShortcutProblem | null => {
    if (conflicts.includes(action)) return "conflict";
    return failedActions.includes(action) ? "failed" : null;
  };

  const resetButton = (
    <Button isSmall onClick={resetAll}>
      {t("shortcuts.reset")}
    </Button>
  );

  return (
    <Panel title={t("shortcuts.panel")} actions={resetButton}>
      {SHORTCUT_ACTIONS.map((action) => (
        <ShortcutRow
          key={action}
          name={t(`shortcuts.${action}`)}
          shortcut={bindings[action]}
          problem={problemOf(action)}
          onRebind={(shortcut) => rebind(action, shortcut)}
        />
      ))}
      <p className={styles.hint}>{t("shortcuts.hint")}</p>
    </Panel>
  );
}
