import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useBroadcastStore } from "../../stores/broadcastStore";
import styles from "./RiskGate.module.css";

const RISK_POINTS = ["unofficial", "penalty", "yourAccount", "trySecondary"] as const;

interface RiskGateProps {
  onAccept: () => void;
}

/** Go-live stays locked until the streamer has read the risks and ticked the box. */
export function RiskGate({ onAccept }: RiskGateProps) {
  const { t } = useTranslation("live");
  const isSupported = useBroadcastStore((state) => state.isSupported);
  const [isChecked, setIsChecked] = useState(false);
  return (
    <Panel title={t("gate.panel")}>
      <strong className={styles.heading}>{t("gate.heading")}</strong>
      <p className={styles.text}>{t(isSupported === false ? "gate.bodyUnsupported" : "gate.body")}</p>
      <div className={styles.risk}>
        <strong className={styles.riskTitle}>{t("gate.riskTitle")}</strong>
        <ol className={styles.points}>
          {RISK_POINTS.map((point) => (
            <li key={point}>
              <strong>{t(`gate.risk.${point}.lead`)}</strong>
              {t(`gate.risk.${point}.rest`)}
            </li>
          ))}
        </ol>
      </div>
      <label className={styles.confirm}>
        <input type="checkbox" checked={isChecked} onChange={(event) => setIsChecked(event.target.checked)} />
        {t("gate.confirm")}
      </label>
      <Button variant="primary" className={styles.enable} disabled={!isChecked} onClick={onAccept}>
        {t("gate.enable")}
      </Button>
      <p className={styles.text}>{t("gate.keychainNote")}</p>
    </Panel>
  );
}
