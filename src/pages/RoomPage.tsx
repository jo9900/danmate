import { useTranslation } from "react-i18next";
import { FlowNotices } from "../components/FlowNotices";
import { PageFrame } from "../components/PageFrame";
import { VoiceQueuePanel, VoiceVolumePanel } from "../features/voice";
import { useSessionStore } from "../stores/sessionStore";
import layout from "../components/Layout.module.css";
import { AlertsPanel } from "./room/AlertsPanel";
import { ChatConnectionNotice } from "./room/ChatConnectionNotice";
import { ChatPanel } from "./room/ChatPanel";
import { GoalPanel } from "./room/GoalPanel";
import { LoginPrompt } from "./room/LoginPrompt";
import { RoomActions } from "./room/RoomActions";
import { RoomFacts } from "./room/RoomFacts";
import { RoomHeader } from "./room/RoomHeader";
import { StatsPanel } from "./room/StatsPanel";
import styles from "./RoomPage.module.css";

export function RoomPage() {
  const { t } = useTranslation("room");
  const isLoggedIn = useSessionStore((state) => state.login.loggedIn);

  if (!isLoggedIn) {
    return (
      <PageFrame title={t("title")} status={t("notLoggedIn")}>
        <LoginPrompt />
      </PageFrame>
    );
  }

  return (
    <PageFrame title={t("title")} headerExtra={<RoomHeader />} status={<RoomFacts />} actions={<RoomActions />}>
      <div className={layout.column}>
        <FlowNotices />
        <ChatConnectionNotice />
        <ChatPanel />
        <div className={styles.bottom}>
          <div className={styles.voiceCell}>
            <VoiceQueuePanel />
          </div>
          <div className={styles.voiceCell}>
            <VoiceVolumePanel />
          </div>
          <GoalPanel />
        </div>
      </div>
      <div className={layout.side}>
        <AlertsPanel />
        <StatsPanel />
      </div>
    </PageFrame>
  );
}
