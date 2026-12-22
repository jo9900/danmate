import { useTranslation } from "react-i18next";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import { SegmentedControl } from "../components/SegmentedControl";
import { useLanguage } from "../hooks/useLanguage";
import { LANGUAGES } from "../i18n";
import layout from "../components/Layout.module.css";
import styles from "./SettingsPage.module.css";

const LANGUAGE_OPTIONS = LANGUAGES.map((language) => ({ value: language.code, label: language.label }));

export function SettingsPage() {
  const { t } = useTranslation();
  const { language, setLanguage } = useLanguage();
  return (
    <PageFrame title={t("settings.title")}>
      <div className={layout.column}>
        <Panel title={t("settings.general")}>
          <div className={styles.row}>
            <span className={styles.rowLabel}>{t("settings.language")}</span>
            <SegmentedControl
              label={t("settings.language")}
              options={LANGUAGE_OPTIONS}
              value={language}
              onChange={setLanguage}
            />
          </div>
        </Panel>
        <Panel title={t("settings.shortcuts")} emptyText={t("settings.shortcutsEmpty")} />
      </div>
      <div className={layout.column}>
        <Panel title={t("settings.account")} emptyText={t("settings.accountEmpty")} />
        <Panel title={t("settings.data")} emptyText={t("settings.dataEmpty")} />
      </div>
    </PageFrame>
  );
}
