import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ConfirmButton } from "../../components/ConfirmButton";
import { useVoiceSummary, voiceActions } from "../../features/voice";
import { useStopLive } from "../../hooks/useStopLive";
import { connectDanmaku, disconnectDanmaku } from "../../services/bilibili";
import { useLiveStore } from "../../stores/liveStore";
import { useOverlayStore } from "../../stores/overlayStore";
import { useSessionStore } from "../../stores/sessionStore";

function ChatConnectionButton() {
  const { t } = useTranslation("room");
  const connectionState = useLiveStore((state) => state.connection.state);
  // While an attempt is running or waiting to be retried, the button ends it.
  const isActive = connectionState === "connected" || connectionState === "connecting" || connectionState === "error";
  const label = connectionState === "error" ? "actions.stopRetrying" : isActive ? "actions.disconnectChat" : "actions.connectChat";
  const toggle = () => {
    void (isActive ? disconnectDanmaku() : connectDanmaku()).catch(() => undefined);
  };
  return <Button onClick={toggle}>{t(label)}</Button>;
}

/** Footer buttons of the live room. */
export function RoomActions() {
  const { t } = useTranslation("room");
  const isOverlayVisible = useOverlayStore((state) => state.status.visible);
  const toggleOverlay = useOverlayStore((state) => state.toggleVisible);
  const isLive = useSessionStore((state) => state.isLive);
  const { isPaused } = useVoiceSummary();
  const { isStopping, stop } = useStopLive();

  return (
    <>
      <Button aria-pressed={isOverlayVisible} onClick={toggleOverlay}>
        {t(isOverlayVisible ? "actions.overlayOn" : "actions.overlayOff")}
      </Button>
      <Button onClick={() => voiceActions.togglePause()}>
        {t(isPaused ? "actions.resumeVoice" : "actions.pauseVoice")}
      </Button>
      <ChatConnectionButton />
      {isLive && (
        <ConfirmButton
          label={t("actions.stopLive")}
          question={t("actions.stopLiveQuestion")}
          confirmLabel={t("actions.stopLiveConfirm")}
          disabled={isStopping}
          onConfirm={stop}
        />
      )}
    </>
  );
}
