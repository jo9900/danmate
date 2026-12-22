import { useTranslation } from "react-i18next";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";

export function VoicePage() {
  const { t } = useTranslation();
  return (
    <PageFrame title={t("voice.title")} hint={t("voice.hint")}>
      <div className={layout.side}>
        <Panel title={t("voice.providers")} emptyText={t("voice.providersEmpty")} />
      </div>
      <Panel title={t("voice.config")} emptyText={t("voice.configEmpty")} />
      <div className={layout.side}>
        <Panel title={t("voice.rules")} emptyText={t("voice.rulesEmpty")} />
      </div>
    </PageFrame>
  );
}
