import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import styles from "./AccountPanel.module.css";

interface AccountPanelProps {
  uid: string | null;
  onSignOut: () => void;
}

export function AccountPanel({ uid, onSignOut }: AccountPanelProps) {
  const { t } = useTranslation();
  return (
    <Panel title={t("goLive.account")}>
      <div className={styles.row}>
        <div className={styles.info}>
          <strong>{t("goLive.loggedIn")}</strong>
          <span className={styles.sub}>{t("goLive.uid", { uid })}</span>
        </div>
        <Button variant="danger" onClick={onSignOut}>
          {t("goLive.signOut")}
        </Button>
      </div>
      <p className={styles.sub}>{t("goLive.nextStep")}</p>
    </Panel>
  );
}
