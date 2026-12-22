import { describe, expect, it } from "vitest";
import type { LiveEvent } from "../types/liveEvent";
import { applyLiveEvent, emptyLiveFeed, MAX_ALERTS, MAX_EVENTS, type LiveFeedState } from "./liveReducer";

const base = { tsMs: 0, user: "viewer", uid: 1 };

function chat(id: number): LiveEvent {
  return { ...base, id, kind: "chat", text: `line ${id}` };
}

function gift(id: number): LiveEvent {
  return { ...base, id, kind: "gift", giftName: "flower", count: 10, priceCny: 1 };
}

function feed(events: LiveEvent[]): LiveFeedState {
  return events.reduce(applyLiveEvent, emptyLiveFeed());
}

describe("applyLiveEvent", () => {
  it("counts each kind of event in its own counter", () => {
    const state = feed([
      chat(1),
      chat(2),
      gift(3),
      { ...base, id: 4, kind: "superChat", text: "hi", priceCny: 30 },
      { ...base, id: 5, kind: "follow" },
      { ...base, id: 6, kind: "guard", level: 3, months: 1 },
      { ...base, id: 7, kind: "enter" },
    ]);
    expect(state.counters).toEqual({ chat: 2, gifts: 1, superChats: 1, follows: 1, guards: 1 });
    expect(state.events).toHaveLength(7);
  });

  it("counts a gift combo once, whatever its size", () => {
    expect(feed([gift(1), gift(2)]).counters.gifts).toBe(2);
  });

  it("lists gifts, super chats, guard purchases and follows as alerts, in order", () => {
    const state = feed([
      chat(1),
      gift(2),
      { ...base, id: 3, kind: "enter" },
      { ...base, id: 4, kind: "follow" },
      { ...base, id: 5, kind: "superChat", text: "hi", priceCny: 30 },
      { ...base, id: 6, kind: "guard", level: 1, months: 1 },
    ]);
    expect(state.alerts.map((alert) => alert.id)).toEqual([2, 4, 5, 6]);
  });

  it("keeps only the newest events once the cap is reached", () => {
    const total = MAX_EVENTS + 25;
    const state = feed(Array.from({ length: total }, (_, index) => chat(index + 1)));
    expect(state.events).toHaveLength(MAX_EVENTS);
    expect(state.events[0].id).toBe(26);
    expect(state.events[MAX_EVENTS - 1].id).toBe(total);
    expect(state.counters.chat).toBe(total);
  });

  it("caps the alerts list separately", () => {
    const state = feed(Array.from({ length: MAX_ALERTS + 5 }, (_, index) => gift(index + 1)));
    expect(state.alerts).toHaveLength(MAX_ALERTS);
    expect(state.alerts[0].id).toBe(6);
  });

  it("does not change the state it was given", () => {
    const before = emptyLiveFeed();
    applyLiveEvent(before, chat(1));
    expect(before).toEqual(emptyLiveFeed());
  });
});
