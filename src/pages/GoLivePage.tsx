import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import { useLoginStatus } from "../hooks/useLoginStatus";
import { useStoredFlag } from "../hooks/useStoredFlag";
import layout from "../components/Layout.module.css";
import { AccountPanel } from "./goLive/AccountPanel";
import { QrLoginPanel } from "./goLive/QrLoginPanel";
import { RiskGate } from "./goLive/RiskGate";

const RISK_ACCEPTED_KEY = "danmate.goLive.riskAccepted";

export function GoLivePage() {
  const { t } = useTranslation();
  const [isRiskAccepted, setIsRiskAccepted] = useStoredFlag(RISK_ACCEPTED_KEY);
  const { status, refresh, signOut } = useLoginStatus();

  const startButton = (
    <Button variant="primary" disabled>
      {t("goLive.start")}
    </Button>
  );

  if (status.loggedIn) {
    return (
      <PageFrame title={t("goLive.title")} status={t("goLive.statusOffline")} actions={startButton}>
        <AccountPanel uid={status.uid} onSignOut={() => void signOut()} />
      </PageFrame>
    );
  }

  return (
    <PageFrame title={t("goLive.title")} hint={t("goLive.hint")} status={t("goLive.statusLoggedOut")} actions={startButton}>
      {isRiskAccepted ? (
        <>
          <Panel title={t("goLive.enable")} emptyText={t("goLive.enabledBody")} />
          <div className={layout.side}>
            <QrLoginPanel onDone={() => void refresh()} />
          </div>
        </>
      ) : (
        <>
          <RiskGate onAccept={() => setIsRiskAccepted(true)} />
          <div className={layout.side}>
            <Panel title={t("goLive.login")} emptyText={t("goLive.loginEmpty")} />
          </div>
        </>
      )}
    </PageFrame>
  );
}
