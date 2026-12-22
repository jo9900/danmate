import { useTranslation } from "react-i18next";
import { Icon } from "../../components/Icon";
import { Panel } from "../../components/Panel";
import { ToggleRow } from "../../components/SettingRow";
import { Slider } from "../../components/Slider";
import { useShortcutBindings } from "../../hooks/useShortcutBindings";
import { IS_MAC } from "../../utils/platform";
import { formatShortcut } from "../../utils/shortcut";
import { FONT_SIZE_RANGE, OPACITY_RANGE, type WidgetPrefs } from "../../utils/widgetConfig";
import styles from "./StylePanel.module.css";

interface StylePanelProps {
  prefs: WidgetPrefs;
  isLocked: boolean;
  onChange: (patch: Partial<WidgetPrefs>) => void;
  onToggleLock: () => void;
}

/** Look of the widgets, and the overlay lock with its shortcut. */
export function StylePanel({ prefs, isLocked, onChange, onToggleLock }: StylePanelProps) {
  const { t } = useTranslation("overlay");
  const { bindings } = useShortcutBindings();
  return (
    <Panel title={t("style.panel")} className={styles.panel}>
      <Slider
        label={t("style.opacity")}
        valueText={t("style.opacityValue", { value: prefs.opacity })}
        value={prefs.opacity}
        min={OPACITY_RANGE.min}
        max={OPACITY_RANGE.max}
        onChange={(opacity) => onChange({ opacity })}
      />
      <Slider
        label={t("style.fontSize")}
        valueText={t("style.fontSizeValue", { value: prefs.fontSize })}
        value={prefs.fontSize}
        min={FONT_SIZE_RANGE.min}
        max={FONT_SIZE_RANGE.max}
        onChange={(fontSize) => onChange({ fontSize })}
      />
      <ToggleRow title={t("style.lock")} sub={t("style.lockSub")} isOn={isLocked} onToggle={onToggleLock} />
      <div className={styles.shortcut}>
        <Icon name="lock" size={14} />
        <span className={styles.shortcutLabel}>{t("style.lockShortcut")}</span>
        <kbd className={styles.keys}>{formatShortcut(bindings.toggleLock, IS_MAC)}</kbd>
      </div>
    </Panel>
  );
}
