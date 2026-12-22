import type { TFunction } from "i18next";
import type { LiveEvent } from "../types/liveEvent";

const GUARD_LEVELS = [1, 2, 3];
const DEFAULT_GUARD_LEVEL = 3;

/** One-line description of an event. `t` must be bound to the `room` namespace. */
export function describeEvent(t: TFunction<"room">, event: LiveEvent): string {
  switch (event.kind) {
    case "chat":
      return `${event.user} ${event.text}`;
    case "gift":
      return t("event.gift", { user: event.user, gift: event.giftName, amount: event.count });
    case "superChat":
      return t("event.superChat", { user: event.user, price: event.priceCny });
    case "guard": {
      const level = GUARD_LEVELS.includes(event.level) ? event.level : DEFAULT_GUARD_LEVEL;
      return t("event.guard", { user: event.user, tier: t(`guardTier.${level}`) });
    }
    case "follow":
      return t("event.follow", { user: event.user });
    case "enter":
      return t("event.enter", { user: event.user });
  }
}
