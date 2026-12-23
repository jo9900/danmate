import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import { ISSUES_URL, LICENSE_URL, openExternal, REPO_URL } from "../services/links";
import styles from "./AboutPage.module.css";

const LINKS = [
  { id: "issues", url: ISSUES_URL },
  { id: "license", url: LICENSE_URL },
] as const;

function openLink(url: string): void {
  void openExternal(url).catch(() => undefined);
}

export function AboutPage() {
  const { t } = useTranslation("about");
  return (
    <PageFrame title={t("title")} status={t("status", { version: __APP_VERSION__ })}>
      <Panel title={t("about")}>
        <div className={styles.identity}>
          <span className={styles.logo} aria-hidden="true">
            D
          </span>
          <div>
            <div className={styles.appName}>{t("appName")}</div>
            <div className={styles.sub}>{t("versionLine", { version: __APP_VERSION__ })}</div>
          </div>
        </div>
        <div>
          <strong>{t("dataTitle")}</strong>
          <p className={styles.sub}>{t("dataBody")}</p>
        </div>
        <div>
          <strong>{t("disclaimerTitle")}</strong>
          <p className={styles.sub}>{t("disclaimerBody")}</p>
        </div>
        <div className={styles.links}>
          <Button variant="primary" onClick={() => openLink(REPO_URL)}>
            {t("star")}
          </Button>
          {LINKS.map((link) => (
            <Button key={link.id} onClick={() => openLink(link.url)}>
              {t(link.id)}
            </Button>
          ))}
        </div>
      </Panel>
    </PageFrame>
  );
}
