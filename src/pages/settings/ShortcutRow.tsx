import { useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { useShortcutStore } from "../../stores/shortcutStore";
import { IS_MAC } from "../../utils/platform";
import { formatShortcut, shortcutFromKeyPress } from "../../utils/shortcut";
import styles from "./ShortcutRow.module.css";

export type ShortcutProblem = "conflict" | "failed";

const KEYS_LEFT_ALONE = ["Tab"];

interface ShortcutRowProps {
  name: string;
  shortcut: string;
  problem: ShortcutProblem | null;
  onRebind: (shortcut: string) => void;
}

/** One shortcut: click the key combination, then press the new one. */
export function ShortcutRow({ name, shortcut, problem, onRebind }: ShortcutRowProps) {
  const { t } = useTranslation("settings");
  const setGlobalCapturing = useShortcutStore((state) => state.setCapturing);
  const [isCapturing, setIsCapturing] = useState(false);
  const shownShortcut = formatShortcut(shortcut, IS_MAC);

  const setCapturing = (next: boolean) => {
    setIsCapturing(next);
    setGlobalCapturing(next);
  };

  const captureKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (!isCapturing || KEYS_LEFT_ALONE.includes(event.code)) return;
    event.preventDefault();
    if (event.code === "Escape") return setCapturing(false);
    const pressed = shortcutFromKeyPress(event);
    if (!pressed) return;
    onRebind(pressed);
    setCapturing(false);
  };

  return (
    <div className={styles.row}>
      <div className={styles.line}>
        <span className={styles.name}>{name}</span>
        <button
          type="button"
          className={isCapturing ? `${styles.keys} ${styles.capturing}` : styles.keys}
          aria-label={t("shortcuts.change", { name, shortcut: shownShortcut })}
          aria-pressed={isCapturing}
          onClick={() => setCapturing(!isCapturing)}
          onKeyDown={captureKey}
          onBlur={() => isCapturing && setCapturing(false)}
        >
          {isCapturing ? t("shortcuts.capturing") : shownShortcut}
        </button>
      </div>
      {problem && (
        <span className={styles.problem} role="alert">
          {t(`shortcuts.${problem}`)}
        </span>
      )}
    </div>
  );
}
