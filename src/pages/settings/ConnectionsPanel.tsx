import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ConfirmButton } from "../../components/ConfirmButton";
import { Panel } from "../../components/Panel";
import { SettingRow } from "../../components/SettingRow";
import { useNavStore } from "../../stores/navStore";
import { useSessionStore } from "../../stores/sessionStore";
import styles from "./ConnectionsPanel.module.css";

function AccountRow() {
  const { t } = useTranslation("settings");
  const login = useSessionStore((state) => state.login);
  const isLive = useSessionStore((state) => state.isLive);
  const signOut = useSessionStore((state) => state.signOut);
  const setPage = useNavStore((state) => state.setPage);

  if (!login.loggedIn) {
    return (
      <SettingRow title={t("account.bilibili")} sub={t("account.loggedOut")}>
        <Button isSmall onClick={() => setPage("goLive")}>
          {t("account.goLogin")}
        </Button>
      </SettingRow>
    );
  }

  const sub = login.uid ? t("account.loggedInUid", { uid: login.uid }) : t("account.loggedIn");
  return (
    <SettingRow title={t("account.bilibili")} sub={sub}>
      <ConfirmButton
        isSmall
        label={t("account.signOut")}
        question={t("account.signOutQuestion")}
        confirmLabel={t("account.signOut")}
        disabled={isLive}
        onConfirm={() => void signOut().catch(() => undefined)}
      />
    </SettingRow>
  );
}

/** Login state and where chat comes from. */
export function ConnectionsPanel() {
  const { t } = useTranslation("settings");
  return (
    <Panel title={t("account.panel")}>
      <AccountRow />
      <SettingRow title={t("account.chatSource")} sub={t("account.chatSourceSub")}>
        <span className={styles.tag}>{t("account.sameLogin")}</span>
      </SettingRow>
    </Panel>
  );
}
