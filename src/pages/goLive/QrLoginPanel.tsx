import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useQrLogin, type QrLoginPhase } from "../../hooks/useQrLogin";
import styles from "./QrLoginPanel.module.css";

const NEEDS_RESTART: readonly QrLoginPhase[] = ["expired", "error"];
const STEPS = ["waiting", "scanned", "expired", "done"] as const;

interface QrLoginPanelProps {
  onDone: () => void;
}

export function QrLoginPanel({ onDone }: QrLoginPanelProps) {
  const { t } = useTranslation("live");
  const { phase, qrImage, restart } = useQrLogin(true, onDone);
  const needsRestart = NEEDS_RESTART.includes(phase);
  const isOffTrack = phase === "loading" || phase === "error";
  return (
    <Panel title={t("login.panel")}>
      <strong className={styles.heading}>{t("login.scanHeading")}</strong>
      <div className={needsRestart ? `${styles.qr} ${styles.dimmed}` : styles.qr}>
        {qrImage && <img src={qrImage} alt={t("login.qrAlt")} className={styles.image} />}
      </div>
      {isOffTrack && (
        <p className={styles.phase} role="status">
          {t(`login.phase.${phase}`)}
        </p>
      )}
      <ol className={styles.steps} aria-live="polite">
        {STEPS.map((step) => (
          <li
            key={step}
            className={step === phase ? `${styles.step} ${styles.current}` : styles.step}
            aria-current={step === phase ? "step" : undefined}
          >
            {t(`login.phase.${step}`)}
          </li>
        ))}
      </ol>
      {needsRestart && (
        <Button variant="primary" className={styles.restart} onClick={restart}>
          {t("login.refreshQr")}
        </Button>
      )}
    </Panel>
  );
}
