import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { CopyButton } from "../../components/CopyButton";
import { FlowNotices } from "../../components/FlowNotices";
import { Icon } from "../../components/Icon";
import { Panel } from "../../components/Panel";
import { TextField } from "../../components/TextField";
import { useAutoMask } from "../../hooks/useAutoMask";
import { useSessionStore } from "../../stores/sessionStore";
import { FaceAuthNotice } from "./FaceAuthNotice";
import { ObsBlock } from "./ObsBlock";
import styles from "./StreamPanel.module.css";

function StreamFields() {
  const { t } = useTranslation("live");
  const stream = useSessionStore((state) => state.stream);
  const isLive = useSessionStore((state) => state.isLive);
  const [isKeyRevealed, toggleKey] = useAutoMask();
  const placeholder = t("stream.afterStart");

  return (
    <>
      <TextField
        label={t("stream.server")}
        readOnly
        isMono
        value={stream?.server ?? ""}
        placeholder={placeholder}
        trailing={<CopyButton text={stream?.server ?? null} />}
      />
      <TextField
        label={t("stream.key")}
        readOnly
        isMono
        autoComplete="off"
        type={isKeyRevealed ? "text" : "password"}
        value={stream?.key ?? ""}
        placeholder={placeholder}
        trailing={
          <>
            <Button disabled={!stream} aria-pressed={isKeyRevealed} onClick={toggleKey}>
              <Icon name="eye" size={14} />
              {t(isKeyRevealed ? "stream.hide" : "stream.show")}
            </Button>
            <CopyButton text={stream?.key ?? null} />
          </>
        }
      />
      <p className={styles.hint}>{t(isLive && !stream ? "stream.notKept" : "stream.keyHint")}</p>
    </>
  );
}

interface StreamPanelProps {
  /** Starts the stream again, after face verification. */
  onRetry: () => void;
}

/** Server address, stream key and the OBS connection. */
export function StreamPanel({ onRetry }: StreamPanelProps) {
  const { t } = useTranslation("live");
  const flowError = useSessionStore((state) => state.flowError);
  const faceAuthUrl = flowError?.code === "needFaceAuth" ? (flowError.detail ?? null) : null;

  return (
    <Panel title={t("stream.panel")}>
      {flowError?.code === "needFaceAuth" && <FaceAuthNotice url={faceAuthUrl} onRetry={onRetry} />}
      <FlowNotices />
      <StreamFields />
      <ObsBlock />
      <p className={styles.reminder}>{t("reminder")}</p>
    </Panel>
  );
}
