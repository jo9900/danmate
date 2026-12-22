import type { FollowEvent, GiftEvent, GuardEvent, LiveEvent, SuperChatEvent } from "../types/liveEvent";

export const MAX_EVENTS = 500;
export const MAX_ALERTS = 100;

export type AlertEvent = GiftEvent | SuperChatEvent | GuardEvent | FollowEvent;

export interface SessionCounters {
  chat: number;
  /** Number of gift events; a combo counts once. */
  gifts: number;
  superChats: number;
  follows: number;
  guards: number;
}

export interface LiveFeedState {
  /** Oldest first, at most `MAX_EVENTS`. */
  events: LiveEvent[];
  /** Oldest first, at most `MAX_ALERTS`. */
  alerts: AlertEvent[];
  counters: SessionCounters;
}

const COUNTER_BY_KIND: Partial<Record<LiveEvent["kind"], keyof SessionCounters>> = {
  chat: "chat",
  gift: "gifts",
  superChat: "superChats",
  follow: "follows",
  guard: "guards",
};

export function emptyLiveFeed(): LiveFeedState {
  return { events: [], alerts: [], counters: { chat: 0, gifts: 0, superChats: 0, follows: 0, guards: 0 } };
}

export function isAlertEvent(event: LiveEvent): event is AlertEvent {
  return event.kind === "gift" || event.kind === "superChat" || event.kind === "guard" || event.kind === "follow";
}

function appendCapped<T>(list: readonly T[], item: T, max: number): T[] {
  const next = [...list, item];
  return next.length > max ? next.slice(next.length - max) : next;
}

function countEvent(counters: SessionCounters, event: LiveEvent): SessionCounters {
  const counter = COUNTER_BY_KIND[event.kind];
  if (!counter) return counters;
  return { ...counters, [counter]: counters[counter] + 1 };
}

export function applyLiveEvent(state: LiveFeedState, event: LiveEvent): LiveFeedState {
  return {
    events: appendCapped(state.events, event, MAX_EVENTS),
    alerts: isAlertEvent(event) ? appendCapped(state.alerts, event, MAX_ALERTS) : state.alerts,
    counters: countEvent(state.counters, event),
  };
}
