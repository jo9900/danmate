import { useTranslation } from "react-i18next";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";
import styles from "./AboutPage.module.css";

export function AboutPage() {
  const { t } = useTranslation();
  return (
    <PageFrame title={t("about.title")} status={`${t("status.version")} ${__APP_VERSION__}`}>
      <div className={layout.side}>
        <Panel title={t("about.sponsor")}>
          <strong className={styles.sponsorTitle}>{t("about.sponsorTitle")}</strong>
          <div className={styles.qr}>{t("about.qrPlaceholder")}</div>
          <p className={styles.centered}>{t("about.sponsorBody")}</p>
        </Panel>
      </div>
      <Panel title={t("about.about")}>
        <div>
          <div className={styles.appName}>{t("about.appName")}</div>
          <div className={styles.sub}>{t("about.license")}</div>
        </div>
        <div>
          <strong>{t("about.dataTitle")}</strong>
          <p className={styles.sub}>{t("about.dataBody")}</p>
        </div>
        <div>
          <strong>{t("about.disclaimerTitle")}</strong>
          <p className={styles.sub}>{t("about.disclaimerBody")}</p>
        </div>
      </Panel>
    </PageFrame>
  );
}
