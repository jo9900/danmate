import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { useGoal } from "../../hooks/useGoal";
import { usePreviewEvents, type PreviewRow } from "../../hooks/usePreviewEvents";
import type { EnterEvent } from "../../types/liveEvent";
import { describeEvent } from "../../utils/eventText";
import { formatCount } from "../../utils/format";
import { goalProgress } from "../../utils/goal";
import type { WidgetPrefs } from "../../utils/widgetConfig";
import styles from "./OverlayPreview.module.css";

// Opacity and font size are continuous values chosen with sliders, so they
// reach the stylesheet as custom properties instead of class names.
interface PreviewVariables extends CSSProperties {
  "--preview-opacity": number;
  "--preview-font-size": string;
}

const PERCENT = 100;

interface PreviewRowsProps {
  rows: readonly PreviewRow[];
  enter: EnterEvent | null;
}

function PreviewRows({ rows, enter }: PreviewRowsProps) {
  const { t } = useTranslation("room");
  return (
    <div className={styles.chatBox}>
      {rows.map((row) =>
        row.kind === "superChat" ? (
          <div key={row.id} className={styles.superChat}>
            <span className={styles.superChatHead}>{describeEvent(t, row)}</span>
            {row.text}
          </div>
        ) : (
          <div key={row.id} className={styles.chatRow}>
            <span className={styles.user}>{row.user}</span>
            {row.text}
          </div>
        ),
      )}
      {enter && <div className={styles.enterRow}>{describeEvent(t, enter)}</div>}
    </div>
  );
}

function PreviewGoal() {
  const { t } = useTranslation(["overlay", "room"]);
  const { target, current } = useGoal();
  if (target === null) return null;
  return (
    <div className={styles.goalBar}>
      <strong>{t("room:goal.widgetLabel")}</strong>
      <progress value={goalProgress(current, target).ratio} max={1} aria-label={t("room:goal.widgetLabel")} />
      <span className={styles.goalValue}>
        {t("overlay:preview.goalValue", { current: formatCount(current), target: formatCount(target) })}
      </span>
    </div>
  );
}

interface OverlayPreviewProps {
  prefs: WidgetPrefs;
}

/** A local sketch of the overlay widgets with the current settings. Loads nothing remote. */
export function OverlayPreview({ prefs }: OverlayPreviewProps) {
  const { t } = useTranslation("overlay");
  const { t: roomT } = useTranslation("room");
  const { rows, alert, enter, isSample } = usePreviewEvents(prefs);
  const variables: PreviewVariables = {
    "--preview-opacity": prefs.opacity / PERCENT,
    "--preview-font-size": `${prefs.fontSize}px`,
  };

  return (
    <section className={styles.scene} style={variables} aria-label={t("preview.panel")}>
      <div className={styles.labels}>
        <span className={styles.sceneLabel}>{t("preview.scene")}</span>
        {isSample && <span className={styles.sampleTag}>{t("preview.sample")}</span>}
      </div>
      <div className={styles.widgets}>
        <div className={styles.alertSlot}>
          {alert && (
            <div className={styles.alert}>
              <span className={styles.alertHead}>{t("preview.thanks")}</span>
              <strong className={styles.alertBody}>{describeEvent(roomT, alert)}</strong>
            </div>
          )}
        </div>
        {prefs.showChat && <PreviewRows rows={rows} enter={enter} />}
      </div>
      {prefs.showGoal && <PreviewGoal />}
    </section>
  );
}
