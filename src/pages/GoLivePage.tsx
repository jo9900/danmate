import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";
import styles from "./GoLivePage.module.css";

export function GoLivePage() {
  const { t } = useTranslation();
  return (
    <PageFrame
      title={t("goLive.title")}
      hint={t("goLive.hint")}
      status={t("goLive.statusOffline")}
      actions={
        <Button variant="primary" disabled>
          {t("goLive.start")}
        </Button>
      }
    >
      <Panel title={t("goLive.enable")}>
        <p className={styles.text}>{t("goLive.enableBody")}</p>
        <div className={styles.risk}>
          <strong className={styles.riskTitle}>{t("goLive.riskTitle")}</strong>
          <span>{t("goLive.riskBody")}</span>
        </div>
      </Panel>
      <div className={layout.side}>
        <Panel title={t("goLive.login")} emptyText={t("goLive.loginEmpty")} />
      </div>
    </PageFrame>
  );
}
