import { useTranslation } from "react-i18next";
import { StatusFacts, type StatusFact } from "../../components/StatusFacts";
import { useVoiceSummary } from "../../features/voice";
import { useLiveStore } from "../../stores/liveStore";
import { formatCount } from "../../utils/format";

/** Footer facts of the live room: chat connection and read-aloud totals. */
export function RoomFacts() {
  const { t } = useTranslation("room");
  const connectionState = useLiveStore((state) => state.connection.state);
  const chatCount = useLiveStore((state) => state.counters.chat);
  const { charsRead, providerLabel } = useVoiceSummary();

  const facts: StatusFact[] = [
    { label: t("facts.chat"), value: t(`connection.${connectionState}`) },
    { label: t("facts.chatCount"), value: formatCount(chatCount) },
    { label: t("facts.charsRead"), value: formatCount(charsRead) },
  ];
  if (providerLabel) facts.push({ label: t("facts.voice"), value: providerLabel });

  return <StatusFacts facts={facts} />;
}
