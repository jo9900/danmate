import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ToggleRow } from "../../components/SettingRow";
import { Slider } from "../../components/Slider";
import { useLayout } from "../../hooks/useBroadcastChoices";
import { useGoal } from "../../hooks/useGoal";
import { useTestAlert } from "../../hooks/useTestAlert";
import { useSessionStore } from "../../stores/sessionStore";
import { DEFAULT_LAYOUT, PICTURE_FONT_RANGE, WIDGET_IDS, type WidgetId } from "../../utils/broadcast";
import styles from "./MixPanel.module.css";

/** Which widgets the audience sees in the picture. Their frames are dragged in the preview above. */
export function WidgetsTab() {
  const { t } = useTranslation("broadcast");
  const [layout, setLayout] = useLayout();
  const { target } = useGoal();
  const isLive = useSessionStore((state) => state.isLive);
  const testAlert = useTestAlert();

  const subText = (id: WidgetId) => {
    if (id === "goal" && target === null) return t("widgets.goal.subNone");
    return t(`widgets.${id}.sub`);
  };

  return (
    <div className={styles.widgets}>
      <div className={styles.toggles}>
        {WIDGET_IDS.map((id) => (
          <ToggleRow
            key={id}
            title={t(`widgets.${id}.title`)}
            sub={subText(id)}
            isOn={layout[id].isOn}
            onToggle={(isOn) => setLayout({ ...layout, [id]: { ...layout[id], isOn } })}
          />
        ))}
      </div>
      <div className={styles.look}>
        <Slider
          label={t("widgets.fontSize")}
          valueText={String(layout.fontSize)}
          value={layout.fontSize}
          min={PICTURE_FONT_RANGE.min}
          max={PICTURE_FONT_RANGE.max}
          onChange={(fontSize) => setLayout({ ...layout, fontSize })}
        />
        <p className={styles.note}>{t("widgets.dragHint")}</p>
        <div className={styles.buttons}>
          <Button isSmall disabled={isLive} onClick={testAlert.send}>
            {t("widgets.test")}
          </Button>
          <Button isSmall onClick={() => setLayout(DEFAULT_LAYOUT)}>
            {t("widgets.reset")}
          </Button>
        </div>
        {testAlert.hasFailed && <p className={styles.note}>{t("widgets.testFailed")}</p>}
      </div>
    </div>
  );
}
