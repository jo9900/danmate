import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useQrLogin, type QrLoginPhase } from "../../hooks/useQrLogin";
import styles from "./QrLoginPanel.module.css";

const NEEDS_RESTART: readonly QrLoginPhase[] = ["expired", "error"];

interface QrLoginPanelProps {
  onDone: () => void;
}

export function QrLoginPanel({ onDone }: QrLoginPanelProps) {
  const { t } = useTranslation();
  const { phase, qrImage, restart } = useQrLogin(true, onDone);
  const needsRestart = NEEDS_RESTART.includes(phase);
  return (
    <Panel title={t("goLive.login")}>
      <strong className={styles.heading}>{t("goLive.scanHeading")}</strong>
      <div className={needsRestart ? `${styles.qr} ${styles.dimmed}` : styles.qr}>
        {qrImage && <img src={qrImage} alt={t("goLive.qrAlt")} className={styles.image} />}
      </div>
      <p className={styles.phase} role="status">
        {t(`goLive.phase.${phase}`)}
      </p>
      {needsRestart && (
        <Button variant="primary" className={styles.restart} onClick={restart}>
          {t("goLive.refreshQr")}
        </Button>
      )}
    </Panel>
  );
}
