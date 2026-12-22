import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ConfirmButton } from "../../components/ConfirmButton";
import { PageFrame } from "../../components/PageFrame";
import { StatusFacts, type StatusFact } from "../../components/StatusFacts";
import { useElapsed } from "../../hooks/useElapsed";
import { useGoLiveForm, type GoLiveForm } from "../../hooks/useGoLiveForm";
import { useStopLive } from "../../hooks/useStopLive";
import { useLiveStore } from "../../stores/liveStore";
import { useSessionStore } from "../../stores/sessionStore";
import { LiveInfoPanel } from "./LiveInfoPanel";
import { StreamPanel } from "./StreamPanel";
import styles from "./LiveConsole.module.css";

function GoLiveFacts() {
  const { t } = useTranslation("live");
  const isLive = useSessionStore((state) => state.isLive);
  const roomId = useSessionStore((state) => state.room?.roomId);
  const elapsed = useElapsed(useSessionStore((state) => state.liveStartedAtMs));
  const connectionState = useLiveStore((state) => state.connection.state);

  const liveText = elapsed ? t("status.liveFor", { elapsed }) : t("status.live");
  const facts: StatusFact[] = [{ label: t("status.label"), value: isLive ? liveText : t("status.offline") }];
  if (roomId) facts.push({ label: t("status.room"), value: String(roomId) });
  facts.push({ label: t("status.chat"), value: t(`connection.${connectionState}`) });
  return <StatusFacts facts={facts} />;
}

interface GoLiveActionsProps {
  form: GoLiveForm;
}

function GoLiveActions({ form }: GoLiveActionsProps) {
  const { t } = useTranslation("live");
  const isLive = useSessionStore((state) => state.isLive);
  const { isStopping, stop } = useStopLive();
  const isBusy = form.isBusy || isStopping;

  return (
    <>
      {!isLive && form.blocker && <span className={styles.blocker}>{t(`blocker.${form.blocker}`)}</span>}
      <Button disabled={isBusy || form.blocker === "noTitle"} onClick={form.saveTitle}>
        <span role="status">{t(form.isTitleSaved ? "actions.titleSaved" : "actions.saveTitle")}</span>
      </Button>
      {isLive ? (
        <ConfirmButton
          label={t("actions.stop")}
          question={t("actions.stopQuestion")}
          confirmLabel={t("actions.stopConfirm")}
          disabled={isBusy}
          onConfirm={stop}
        />
      ) : (
        <Button variant="primary" disabled={isBusy || form.blocker !== null} onClick={form.start}>
          {t(form.isBusy ? "actions.starting" : "actions.start")}
        </Button>
      )}
    </>
  );
}

/** The go-live page once logged in: stream details on the left, address, key and OBS on the right. */
export function LiveConsole() {
  const { t } = useTranslation("live");
  const form = useGoLiveForm();
  const isLive = useSessionStore((state) => state.isLive);

  return (
    <PageFrame
      title={t("title")}
      hint={t(isLive ? "hintLive" : "hintReady")}
      status={<GoLiveFacts />}
      actions={<GoLiveActions form={form} />}
    >
      <LiveInfoPanel form={form} />
      <StreamPanel onRetry={form.startAfterFaceAuth} />
    </PageFrame>
  );
}
