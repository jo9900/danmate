import { useTranslation } from "react-i18next";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";

export function RoomPage() {
  const { t } = useTranslation();
  return (
    <PageFrame title={t("room.title")} status={t("room.notConnected")}>
      <div className={layout.column}>
        <Panel title={t("room.chat")} emptyText={t("room.chatEmpty")} />
        <div className={`${layout.row} ${layout.short}`}>
          <Panel title={t("room.queue")} emptyText={t("room.queueEmpty")} />
          <Panel title={t("room.goal")} emptyText={t("room.goalEmpty")} />
        </div>
      </div>
      <div className={layout.side}>
        <Panel title={t("room.alerts")} emptyText={t("room.alertsEmpty")} />
        <Panel title={t("room.stats")} emptyText={t("room.statsEmpty")} className={layout.short} />
      </div>
    </PageFrame>
  );
}
