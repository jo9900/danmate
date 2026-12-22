import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ConfirmButton } from "../../components/ConfirmButton";
import { Panel } from "../../components/Panel";
import { SettingRow } from "../../components/SettingRow";
import { useLogExport } from "../../hooks/useLogExport";
import { useSessionStore } from "../../stores/sessionStore";
import { clearLocalData } from "../../stores/clearLocalData";

function clearAndReload(): void {
  void clearLocalData().then(() => window.location.reload());
}

/** Log export and wiping everything this app saved on this computer. */
export function DataPanel() {
  const { t } = useTranslation("settings");
  const { outcome, exportToFile } = useLogExport();
  // Clearing signs out, and a signed-out app can no longer end the stream.
  const isLive = useSessionStore((state) => state.isLive);
  return (
    <Panel title={t("data.panel")}>
      <SettingRow title={t("data.exportLogs")} sub={t("data.exportLogsSub")}>
        <Button isSmall onClick={exportToFile}>
          <span role="status">{t(`data.${outcome ?? "export"}`)}</span>
        </Button>
      </SettingRow>
      <SettingRow title={t("data.clear")} sub={t(isLive ? "data.clearWhileLive" : "data.clearSub")}>
        <ConfirmButton
          isSmall
          disabled={isLive}
          label={t("data.clearAction")}
          question={t("data.clearQuestion")}
          confirmLabel={t("data.clearConfirm")}
          onConfirm={clearAndReload}
        />
      </SettingRow>
    </Panel>
  );
}
