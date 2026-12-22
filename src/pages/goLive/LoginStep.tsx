import { useTranslation } from "react-i18next";
import { PageFrame } from "../../components/PageFrame";
import { Panel } from "../../components/Panel";
import { useStoredFlag } from "../../hooks/useStoredFlag";
import { useSessionStore } from "../../stores/sessionStore";
import layout from "../../components/Layout.module.css";
import { QrLoginPanel } from "./QrLoginPanel";
import { RiskGate } from "./RiskGate";
import styles from "./LoginStep.module.css";

const RISK_ACCEPTED_KEY = "danmate.goLive.riskAccepted";

function EnabledPanel() {
  const { t } = useTranslation("live");
  const isLoginExpired = useSessionStore((state) => state.isLoginExpired);
  return (
    <Panel title={t("gate.panel")}>
      {isLoginExpired && (
        <p className={styles.expired} role="alert">
          {t("login.expiredNotice")}
        </p>
      )}
      <strong className={styles.heading}>{t("login.heading")}</strong>
      <ol className={styles.steps}>
        <li>{t("login.step1")}</li>
        <li>{t("login.step2")}</li>
        <li>{t("login.step3")}</li>
      </ol>
      <p className={styles.note}>{t("gate.keychainNote")}</p>
      <p className={styles.note}>{t("reminder")}</p>
    </Panel>
  );
}

/** First-time view of the go-live page: the risk notice, then the QR login. */
export function LoginStep() {
  const { t } = useTranslation("live");
  const [isRiskAccepted, setIsRiskAccepted] = useStoredFlag(RISK_ACCEPTED_KEY);
  const refresh = useSessionStore((state) => state.refresh);

  return (
    <PageFrame title={t("title")} hint={t("hintFirstTime")} status={t("status.loggedOut")}>
      {isRiskAccepted ? <EnabledPanel /> : <RiskGate onAccept={() => setIsRiskAccepted(true)} />}
      <div className={layout.side}>
        {isRiskAccepted ? (
          <QrLoginPanel onDone={() => void refresh()} />
        ) : (
          <Panel title={t("login.panel")} emptyText={t("login.locked")} />
        )}
      </div>
    </PageFrame>
  );
}
