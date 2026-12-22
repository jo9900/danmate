import { useTranslation } from "react-i18next";
import { PageFrame } from "../components/PageFrame";
import { StatusFacts } from "../components/StatusFacts";
import { IS_MAC } from "../utils/platform";
import layout from "../components/Layout.module.css";
import { ConnectionsPanel } from "./settings/ConnectionsPanel";
import { DataPanel } from "./settings/DataPanel";
import { GeneralPanel } from "./settings/GeneralPanel";
import { ShortcutsPanel } from "./settings/ShortcutsPanel";

export function SettingsPage() {
  const { t } = useTranslation("settings");
  const facts = [
    { label: t("facts.version"), value: __APP_VERSION__ },
    { label: t("facts.system"), value: IS_MAC ? "macOS" : "Windows" },
  ];
  return (
    <PageFrame title={t("title")} status={<StatusFacts facts={facts} />}>
      <div className={layout.column}>
        <GeneralPanel />
        <ShortcutsPanel />
      </div>
      <div className={layout.column}>
        <ConnectionsPanel />
        <DataPanel />
      </div>
    </PageFrame>
  );
}
