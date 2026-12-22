import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Panel } from "../../components/Panel";
import { useAutoScroll } from "../../hooks/useAutoScroll";
import { useLiveStore } from "../../stores/liveStore";
import type { LiveEventKind } from "../../types/liveEvent";
import { ChatRow } from "./ChatRow";
import styles from "./ChatPanel.module.css";

const FILTERS = ["all", "chat", "gift", "superChat", "guard", "enter"] as const;
type ChatFilter = (typeof FILTERS)[number];

function matchesFilter(kind: LiveEventKind, filter: ChatFilter): boolean {
  return filter === "all" || kind === filter;
}

interface FilterChipsProps {
  current: ChatFilter;
  onSelect: (filter: ChatFilter) => void;
}

function FilterChips({ current, onSelect }: FilterChipsProps) {
  const { t } = useTranslation("room");
  return (
    <div className={styles.chips} role="group" aria-label={t("filter.label")}>
      {FILTERS.map((filter) => (
        <button
          key={filter}
          type="button"
          className={filter === current ? `${styles.chip} ${styles.chipOn}` : styles.chip}
          aria-pressed={filter === current}
          onClick={() => onSelect(filter)}
        >
          {t(`filter.${filter}`)}
        </button>
      ))}
    </div>
  );
}

export function ChatPanel() {
  const { t } = useTranslation("room");
  const events = useLiveStore((state) => state.events);
  const isConnected = useLiveStore((state) => state.connection.state === "connected");
  const [filter, setFilter] = useState<ChatFilter>("all");
  const visibleEvents = useMemo(() => events.filter((event) => matchesFilter(event.kind, filter)), [events, filter]);
  const lastEventId = visibleEvents.length > 0 ? visibleEvents[visibleEvents.length - 1].id : 0;
  const { listRef, isPaused, pause, resume } = useAutoScroll<HTMLDivElement>(`${filter}:${lastEventId}`);

  const head = (
    <>
      {isPaused && visibleEvents.length > 0 && <span className={styles.paused}>{t("chat.paused")}</span>}
      <FilterChips current={filter} onSelect={setFilter} />
    </>
  );

  return (
    <Panel title={t("chat.title")} actions={head} isFlush>
      <div
        ref={listRef}
        className={styles.list}
        role="log"
        aria-label={t("chat.title")}
        tabIndex={0}
        onPointerEnter={pause}
        onPointerLeave={resume}
      >
        {visibleEvents.length === 0 && (
          <p className={styles.empty}>{t(isConnected ? "chat.emptyConnected" : "chat.empty")}</p>
        )}
        {visibleEvents.map((event) => (
          <ChatRow key={event.id} event={event} />
        ))}
      </div>
    </Panel>
  );
}
