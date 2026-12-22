import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import styles from "./RiskGate.module.css";

interface RiskGateProps {
  onAccept: () => void;
}

export function RiskGate({ onAccept }: RiskGateProps) {
  const { t } = useTranslation();
  const [isChecked, setIsChecked] = useState(false);
  return (
    <Panel title={t("goLive.enable")}>
      <p className={styles.text}>{t("goLive.enableBody")}</p>
      <div className={styles.risk}>
        <strong className={styles.riskTitle}>{t("goLive.riskTitle")}</strong>
        <span>{t("goLive.riskBody")}</span>
      </div>
      <label className={styles.confirm}>
        <input type="checkbox" checked={isChecked} onChange={(event) => setIsChecked(event.target.checked)} />
        {t("goLive.riskConfirm")}
      </label>
      <p className={styles.text}>{t("goLive.keychainNote")}</p>
      <Button variant="primary" className={styles.enable} disabled={!isChecked} onClick={onAccept}>
        {t("goLive.enableAction")}
      </Button>
    </Panel>
  );
}
