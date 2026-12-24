import type { TextSegment } from "../../../services/tts";
import type { LiveEvent } from "../../../types/liveEvent";
import { stripMarkup } from "../sentenceMarkup";
import type { TemplateKind, TemplateOverrides } from "../types";

/** The subset of i18next's `t` the engine needs; keys are relative to the `voice` namespace. */
export type Translate = (key: string, values?: Record<string, string | number>) => string;

const KNOWN_GUARD_LEVELS = [1, 2, 3];
const DEFAULT_GUARD_LEVEL = 3;
const PLACEHOLDER = /\{(\w+)\}/g;

export interface FormatOptions {
  /** Read a chat line without saying who sent it. */
  omitName?: boolean;
  /** Sentences the streamer wrote to replace the built-in ones. */
  templates?: TemplateOverrides;
}

/** A sentence ready to be spoken. */
export interface FormattedLine {
  /** What is shown and what the system voice reads: no pauses or sound tags. */
  text: string;
  /** The same sentence in parts, so a provider can tell the streamer's words from a viewer's. */
  segments: TextSegment[];
}

type Values = Record<string, string | number>;

/** Splits a sentence at its `{name}` placeholders; what fills them is never trusted. */
function fill(template: string, values: Values): TextSegment[] {
  const segments: TextSegment[] = [];
  let lastEnd = 0;
  for (const match of template.matchAll(PLACEHOLDER)) {
    const value = values[match[1]];
    if (value === undefined) continue;
    if (match.index > lastEnd) segments.push({ text: template.slice(lastEnd, match.index), trusted: true });
    segments.push({ text: String(value), trusted: false });
    lastEnd = match.index + match[0].length;
  }
  if (lastEnd < template.length) segments.push({ text: template.slice(lastEnd), trusted: true });
  return segments;
}

function toLine(segments: TextSegment[]): FormattedLine {
  const text = segments.map((segment) => (segment.trusted ? stripMarkup(segment.text) : segment.text)).join("");
  return { text: text.replace(/\s+/g, " ").trim(), segments };
}

/** The built-in sentence with its placeholders left in, or the streamer's own when there is one. */
function templateFor(key: string, values: Values, translate: Translate, custom?: string): string {
  if (custom !== undefined && custom.trim() !== "") return custom;
  const placeholders = Object.fromEntries(Object.keys(values).map((name) => [name, `{${name}}`]));
  return translate(key, placeholders);
}

/** The sentence that is spoken for an event. */
export function formatLine(event: LiveEvent, translate: Translate, options: FormatOptions = {}): FormattedLine {
  const build = (key: string, values: Values, kind?: TemplateKind) =>
    toLine(fill(templateFor(key, values, translate, kind && options.templates?.[kind]), values));

  switch (event.kind) {
    case "chat":
      if (options.omitName) return toLine([{ text: event.text, trusted: false }]);
      return build("templates.chat", { user: event.user, text: event.text });
    case "gift":
      return build("templates.gift", { user: event.user, giftName: event.giftName, count: event.count }, "gift");
    case "superChat":
      return build("templates.superChat", { user: event.user, text: event.text });
    case "guard": {
      const level = KNOWN_GUARD_LEVELS.includes(event.level) ? event.level : DEFAULT_GUARD_LEVEL;
      const values = { user: event.user, levelName: translate(`guardLevels.${level}`) };
      return build("templates.guard", values, "guard");
    }
    case "enter":
      return build("templates.enter", { user: event.user });
    case "follow":
      return build("templates.follow", { user: event.user }, "follow");
  }
}
