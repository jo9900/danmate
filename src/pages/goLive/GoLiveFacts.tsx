import { useTranslation } from "react-i18next";
import { StatusFacts, type StatusFact } from "../../components/StatusFacts";
import { useElapsed } from "../../hooks/useElapsed";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { useLiveStore } from "../../stores/liveStore";
import { useSessionStore } from "../../stores/sessionStore";

const KBPS_PER_MBPS = 1000;

/** Numbers of the running broadcast; empty while nothing is sent. */
function useLineFacts(): StatusFact[] {
  const { t } = useTranslation("broadcast");
  const outlet = useBroadcastStore((state) => state.status?.outlet);
  const encoder = useBroadcastStore((state) => state.status?.encoder);
  if (!outlet) return [];
  const facts: StatusFact[] = [{ label: t("facts.line"), value: t(`facts.${outlet.state}`) }];
  if (outlet.state === "live") {
    facts.push(
      { label: t("facts.rate"), value: t("quality.mbps", { value: (outlet.sentKbps / KBPS_PER_MBPS).toFixed(1) }) },
      { label: t("facts.delay"), value: t("facts.ms", { value: outlet.delayMs }) },
      { label: t("facts.lost"), value: String((encoder?.dropped ?? 0) + outlet.skipped) },
    );
  }
  if (encoder) facts.push({ label: t("facts.encoder"), value: encoder.name });
  return facts;
}

/** Footer facts of the go-live page. */
export function GoLiveFacts() {
  const { t } = useTranslation("live");
  const isLive = useSessionStore((state) => state.isLive);
  const roomId = useSessionStore((state) => state.room?.roomId);
  const elapsed = useElapsed(useSessionStore((state) => state.liveStartedAtMs));
  const connectionState = useLiveStore((state) => state.connection.state);
  const lineFacts = useLineFacts();

  const liveText = elapsed ? t("status.liveFor", { elapsed }) : t("status.live");
  const facts: StatusFact[] = [{ label: t("status.label"), value: isLive ? liveText : t("status.offline") }];
  if (roomId && lineFacts.length === 0) facts.push({ label: t("status.room"), value: String(roomId) });
  facts.push({ label: t("status.chat"), value: t(`connection.${connectionState}`) });
  return <StatusFacts facts={[...facts, ...lineFacts]} />;
}
