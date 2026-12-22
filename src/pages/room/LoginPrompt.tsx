import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Panel } from "../../components/Panel";
import { useNavStore } from "../../stores/navStore";
import styles from "./LoginPrompt.module.css";

/** Shown instead of empty panels while nobody is logged in. */
export function LoginPrompt() {
  const { t } = useTranslation("room");
  const setPage = useNavStore((state) => state.setPage);
  return (
    <Panel title={t("loginPrompt.panel")}>
      <div className={styles.prompt}>
        <strong className={styles.heading}>{t("loginPrompt.heading")}</strong>
        <ol className={styles.steps}>
          <li>{t("loginPrompt.step1")}</li>
          <li>{t("loginPrompt.step2")}</li>
          <li>{t("loginPrompt.step3")}</li>
        </ol>
        <Button variant="primary" onClick={() => setPage("goLive")}>
          {t("loginPrompt.action")}
        </Button>
      </div>
    </Panel>
  );
}
