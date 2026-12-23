import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import { ISSUES_URL, LICENSE_URL, openExternal, REPO_URL } from "../services/links";
import layout from "../components/Layout.module.css";
import { SPONSOR_QR_SRC } from "./about/sponsorQr";
import styles from "./AboutPage.module.css";

const LINKS = [
  { id: "repo", url: REPO_URL },
  { id: "issues", url: ISSUES_URL },
  { id: "license", url: LICENSE_URL },
] as const;

function openLink(url: string): void {
  void openExternal(url).catch(() => undefined);
}

function SponsorQr() {
  const { t } = useTranslation("about");
  if (SPONSOR_QR_SRC === null) return <div className={styles.qr}>{t("qrPlaceholder")}</div>;
  return (
    <div className={styles.qr}>
      <img src={SPONSOR_QR_SRC} alt={t("qrAlt")} className={styles.qrImage} />
    </div>
  );
}

export function AboutPage() {
  const { t } = useTranslation("about");
  return (
    <PageFrame title={t("title")} status={t("status", { version: __APP_VERSION__ })}>
      <div className={layout.side}>
        <Panel title={t("sponsor")}>
          <strong className={styles.sponsorTitle}>{t("sponsorTitle")}</strong>
          <SponsorQr />
          <p className={styles.centered}>{t("sponsorBody")}</p>
          <div className={styles.star}>
            <Button onClick={() => openLink(REPO_URL)}>{t("star")}</Button>
            <span className={styles.sub}>{t("starHint")}</span>
          </div>
        </Panel>
      </div>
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
