import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import styles from "./UnsupportedPanel.module.css";

/** Stands where the preview would be on systems that cannot broadcast yet. */
export function UnsupportedPanel() {
  const { t } = useTranslation("broadcast");
  return (
    <Panel title={t("picture.panel")}>
      <div className={styles.text}>
        <strong className={styles.title}>{t("unsupported.title")}</strong>
        <p>{t("unsupported.text")}</p>
        <p>{t("unsupported.stillWorks")}</p>
      </div>
    </Panel>
  );
}
