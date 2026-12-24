import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ConfirmButton } from "../../components/ConfirmButton";
import { FlowNotices } from "../../components/FlowNotices";
import { PageFrame } from "../../components/PageFrame";
import { useGoLiveForm, type GoLiveForm } from "../../hooks/useGoLiveForm";
import { useStopLive } from "../../hooks/useStopLive";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { useSessionStore } from "../../stores/sessionStore";
import layout from "../../components/Layout.module.css";
import { FaceAuthNotice } from "./FaceAuthNotice";
import { GoLiveFacts } from "./GoLiveFacts";
import { LiveInfoPanel } from "./LiveInfoPanel";
import { MixPanel, type MixTab } from "./MixPanel";
import { PicturePicker } from "./PicturePicker";
import { PreviewPanel } from "./PreviewPanel";
import { SoundPicker } from "./SoundPicker";
import { TroubleNotices } from "./TroubleNotices";
import { UnsupportedPanel } from "./UnsupportedPanel";
import styles from "./LiveConsole.module.css";

interface FormProps {
  form: GoLiveForm;
}

function GoLiveActions({ form }: FormProps) {
  const { t } = useTranslation("live");
  const isLive = useSessionStore((state) => state.isLive);
  const isSupported = useBroadcastStore((state) => state.isSupported);
  const { isStopping, stop } = useStopLive();
  const isBusy = form.isBusy || isStopping;
  const showsStart = !isLive && isSupported === true;

  return (
    <>
      {showsStart && form.blocker && <span className={styles.blocker}>{t(`blocker.${form.blocker}`)}</span>}
      <Button disabled={isBusy || form.blocker === "noTitle"} onClick={form.saveTitle}>
        <span role="status">{t(form.isTitleSaved ? "actions.titleSaved" : "actions.saveTitle")}</span>
      </Button>
      {isLive && (
        <ConfirmButton
          label={t("actions.stop")}
          question={t("actions.stopQuestion")}
          confirmLabel={t("actions.stopConfirm")}
          disabled={isBusy}
          onConfirm={stop}
        />
      )}
      {showsStart && (
        <Button variant="primary" disabled={isBusy || form.blocker !== null} onClick={form.start}>
          {t(form.isBusy ? "actions.starting" : "actions.start")}
        </Button>
      )}
    </>
  );
}

function LiveNotices({ form }: FormProps) {
  const flowError = useSessionStore((state) => state.flowError);
  return (
    <>
      {flowError?.code === "needFaceAuth" && (
        <FaceAuthNotice url={flowError.detail ?? null} onRetry={form.startAfterFaceAuth} />
      )}
      <FlowNotices />
    </>
  );
}

type OpenPicker = "picture" | "sound" | null;

function Studio({ form }: FormProps) {
  const [tab, setTab] = useState<MixTab>("sounds");
  const [picker, setPicker] = useState<OpenPicker>(null);
  const closePicker = () => setPicker(null);
  return (
    <div className={layout.column}>
      <LiveNotices form={form} />
      <TroubleNotices isBusy={form.isBusy} onResume={form.start} onPick={() => setPicker("picture")} />
      <PreviewPanel isEditingWidgets={tab === "widgets"} onPick={() => setPicker("picture")} />
      <MixPanel tab={tab} onSelectTab={setTab} onAddSound={() => setPicker("sound")} />
      {picker === "picture" && <PicturePicker onClose={closePicker} />}
      {picker === "sound" && <SoundPicker onClose={closePicker} />}
    </div>
  );
}

/** The go-live page once logged in: picture and sound on the left, the stream's details on the right. */
export function LiveConsole() {
  const { t } = useTranslation("live");
  const form = useGoLiveForm();
  const isLive = useSessionStore((state) => state.isLive);
  const isSupported = useBroadcastStore((state) => state.isSupported);
  const hint = isSupported === false ? undefined : t(isLive ? "hintLive" : "hintReady");

  return (
    <PageFrame title={t("title")} hint={hint} status={<GoLiveFacts />} actions={<GoLiveActions form={form} />}>
      {isSupported === null && <div className={layout.column} />}
      {isSupported === true && <Studio form={form} />}
      {isSupported === false && (
        <div className={layout.column}>
          <LiveNotices form={form} />
          <UnsupportedPanel />
        </div>
      )}
      <div className={layout.side}>
        <LiveInfoPanel form={form} canBroadcast={isSupported === true} />
      </div>
    </PageFrame>
  );
}
