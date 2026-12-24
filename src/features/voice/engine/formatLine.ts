import type { LiveEvent } from "../../../types/liveEvent";

/** The subset of i18next's `t` the engine needs; keys are relative to the `voice` namespace. */
export type Translate = (key: string, values?: Record<string, string | number>) => string;

const KNOWN_GUARD_LEVELS = [1, 2, 3];
const DEFAULT_GUARD_LEVEL = 3;

export interface FormatOptions {
  /** Read a chat line without saying who sent it. */
  omitName?: boolean;
}

/** The sentence that is spoken for an event. */
export function formatLine(event: LiveEvent, translate: Translate, options: FormatOptions = {}): string {
  switch (event.kind) {
    case "chat":
      if (options.omitName) return event.text;
      return translate("templates.chat", { user: event.user, text: event.text });
    case "gift":
      return translate("templates.gift", { user: event.user, giftName: event.giftName, count: event.count });
    case "superChat":
      return translate("templates.superChat", { user: event.user, text: event.text });
    case "guard": {
      const level = KNOWN_GUARD_LEVELS.includes(event.level) ? event.level : DEFAULT_GUARD_LEVEL;
      return translate("templates.guard", { user: event.user, levelName: translate(`guardLevels.${level}`) });
    }
    case "enter":
      return translate("templates.enter", { user: event.user });
    case "follow":
      return translate("templates.follow", { user: event.user });
  }
}
