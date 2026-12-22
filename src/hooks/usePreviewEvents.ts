import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { isAlertEvent, type AlertEvent } from "../stores/liveReducer";
import { useLiveStore } from "../stores/liveStore";
import type { ChatEvent, EnterEvent, LiveEvent, SuperChatEvent } from "../types/liveEvent";
import type { WidgetPrefs } from "../utils/widgetConfig";

const MAX_PREVIEW_ROWS = 7;
const SAMPLE_CHAT_COUNT = 5;
const SAMPLE_SUPER_CHAT_AFTER = 3;

export type PreviewRow = ChatEvent | SuperChatEvent;

interface PreviewEvents {
  rows: PreviewRow[];
  alert: AlertEvent | null;
  /** The viewer who entered last; null when entries are switched off or none happened. */
  enter: EnterEvent | null;
  /** True when nothing has happened yet and made-up rows are shown instead. */
  isSample: boolean;
}

function buildSampleEvents(t: TFunction<"overlay">): LiveEvent[] {
  const base = { tsMs: 0, uid: 0 };
  const events: LiveEvent[] = [];
  for (let index = 1; index <= SAMPLE_CHAT_COUNT; index += 1) {
    events.push({ ...base, id: -index, kind: "chat", user: t(`sample.user${index}`), text: t(`sample.text${index}`) });
    if (index !== SAMPLE_SUPER_CHAT_AFTER) continue;
    events.push({
      ...base,
      id: -100,
      kind: "superChat",
      user: t("sample.superChatUser"),
      text: t("sample.superChatText"),
      priceCny: 30,
    });
  }
  events.push({ ...base, id: -102, kind: "enter", user: t("sample.enterUser") });
  events.push({
    ...base,
    id: -101,
    kind: "gift",
    user: t("sample.giftUser"),
    giftName: t("sample.giftName"),
    count: 10,
    priceCny: 1,
  });
  return events;
}

function isPreviewRow(event: LiveEvent, prefs: WidgetPrefs): event is PreviewRow {
  return event.kind === "chat" || (event.kind === "superChat" && prefs.showSuperChat);
}

function isShownAlert(event: LiveEvent, prefs: WidgetPrefs): event is AlertEvent {
  if (!isAlertEvent(event) || event.kind === "superChat") return false;
  return event.kind === "follow" ? prefs.showFollow : prefs.showAlerts;
}

/** What the overlay preview shows: recent real events, or sample rows before any arrive. */
export function usePreviewEvents(prefs: WidgetPrefs): PreviewEvents {
  const { t } = useTranslation("overlay");
  const events = useLiveStore((state) => state.events);

  return useMemo(() => {
    const isSample = events.length === 0;
    const source = isSample ? buildSampleEvents(t) : events;
    const rows = source.filter((event) => isPreviewRow(event, prefs)).slice(-MAX_PREVIEW_ROWS);
    const alerts = source.filter((event) => isShownAlert(event, prefs));
    const enters = prefs.showEnter ? source.filter((event) => event.kind === "enter") : [];
    return {
      rows,
      alert: alerts.length > 0 ? alerts[alerts.length - 1] : null,
      enter: enters.length > 0 ? enters[enters.length - 1] : null,
      isSample,
    };
  }, [events, prefs, t]);
}
