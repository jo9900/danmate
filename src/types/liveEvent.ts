interface EventBase {
  id: number;
  tsMs: number;
  user: string;
  uid: number;
}

export interface ChatEvent extends EventBase {
  kind: "chat";
  text: string;
}

export interface GiftEvent extends EventBase {
  kind: "gift";
  giftName: string;
  count: number;
  /** Total for the whole combo, 0 for free gifts. */
  priceCny: number;
}

export interface SuperChatEvent extends EventBase {
  kind: "superChat";
  text: string;
  priceCny: number;
}

export interface GuardEvent extends EventBase {
  kind: "guard";
  /** 1 is the most expensive tier, 3 is captain. */
  level: number;
  months: number;
}

export interface FollowEvent extends EventBase {
  kind: "follow";
}

export interface EnterEvent extends EventBase {
  kind: "enter";
}

export type LiveEvent = ChatEvent | GiftEvent | SuperChatEvent | GuardEvent | FollowEvent | EnterEvent;
export type LiveEventKind = LiveEvent["kind"];

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;
/** What a source publishes; the backend adds `id` and `tsMs`. */
export type LiveEventInput = DistributiveOmit<LiveEvent, "id" | "tsMs">;
