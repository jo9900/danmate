import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import { SegmentedControl } from "../../components/SegmentedControl";
import { SettingRow } from "../../components/SettingRow";
import { useLanguage } from "../../hooks/useLanguage";
import { LANGUAGES } from "../../i18n";
import styles from "./GeneralPanel.module.css";

const LANGUAGE_OPTIONS = LANGUAGES.map((language) => ({ value: language.code, label: language.label }));

export function GeneralPanel() {
  const { t } = useTranslation("settings");
  const { language, setLanguage } = useLanguage();
  return (
    <Panel title={t("general.panel")} className={styles.panel}>
      <SettingRow title={t("general.language")}>
        <SegmentedControl
          label={t("general.language")}
          options={LANGUAGE_OPTIONS}
          value={language}
          onChange={setLanguage}
        />
      </SettingRow>
    </Panel>
  );
}
