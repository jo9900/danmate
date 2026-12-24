import type { LiveEvent, LiveEventKind } from "../../../types/liveEvent";
import { HARD_QUEUE_LIMIT, type ReadRules } from "../types";
import type { TextSegment } from "../../../services/tts";
import type { FormatOptions, FormattedLine } from "./formatLine";
import { containsBlockedWord, countCharacters, isMutedUser, isSymbolsOnly } from "./textRules";

export interface SpokenLine {
  id: number;
  kind: LiveEventKind;
  /** Shown in the queue and read by the system voice. */
  text: string;
  /** The same sentence in parts, for a provider. */
  segments: readonly TextSegment[];
  /** Gifts, Super Chats and guard purchases are read before plain chat. */
  isPriority: boolean;
}

export interface SpeakOutcome {
  /** Set when the configured provider failed and the line was read by the system voice instead. */
  errorCode?: string;
  /** The provider's own short message, when it sent one. */
  errorDetail?: string;
}

export interface SpeakHandle {
  /** Resolves when the line has finished or was cancelled. Never rejects. */
  done: Promise<SpeakOutcome>;
  cancel(): void;
  pause(): void;
  resume(): void;
}

export interface SpeakOptions {
  /** True once the session's character cap has been reached. */
  forceSystemVoice: boolean;
}

export interface EngineSnapshot {
  current: SpokenLine | null;
  queue: readonly SpokenLine[];
  isPaused: boolean;
  charsRead: number;
  /** Error code of the most recent line, or null when it was read normally. */
  lastErrorCode: string | null;
}

export interface EngineDeps {
  formatLine(event: LiveEvent, options: FormatOptions): FormattedLine;
  speak(line: SpokenLine, options: SpeakOptions): SpeakHandle;
  onChange(snapshot: EngineSnapshot): void;
}

export interface VoiceEngine {
  handleEvent(event: LiveEvent): void;
  setRules(rules: ReadRules): void;
  togglePause(): void;
  skip(): void;
  getSnapshot(): EngineSnapshot;
  dispose(): void;
}

interface ActiveLine {
  line: SpokenLine;
  handle: SpeakHandle;
  /** Ends the line if it never reports that it finished. */
  watchdog: ReturnType<typeof setTimeout> | null;
}

/** Reported when a line never finished and was ended by the engine. */
export const STALLED_ERROR = "stalled";
/** Longest a line may take: time to fetch the audio, plus time per character at the slowest speed. */
const MAX_LINE_BASE_MS = 30_000;
const MAX_LINE_MS_PER_CHAR = 600;

const PRIORITY_KINDS: readonly LiveEventKind[] = ["gift", "superChat", "guard"];
const MAX_REMEMBERED_USERS = 500;
/** A chat line sent this soon after the same person's previous one is read without the name again. */
const SAME_SENDER_WINDOW_MS = 5000;

/** The line accepted last, to tell whether the next one continues it. */
interface PreviousLine {
  kind: LiveEventKind;
  uid: number;
  user: string;
  tsMs: number;
}

export const EMPTY_SNAPSHOT: EngineSnapshot = {
  current: null,
  queue: [],
  isPaused: false,
  charsRead: 0,
  lastErrorCode: null,
};

/** What the viewer wrote or chose, without the words the sentence template adds. */
function contentOf(event: LiveEvent): string {
  if (event.kind === "chat" || event.kind === "superChat") return `${event.user} ${event.text}`;
  if (event.kind === "gift") return `${event.user} ${event.giftName}`;
  return event.user;
}

export function createVoiceEngine(deps: EngineDeps, initialRules: ReadRules): VoiceEngine {
  let rules = initialRules;
  let queue: SpokenLine[] = [];
  let active: ActiveLine | null = null;
  let isPaused = false;
  let isDisposed = false;
  let charsRead = 0;
  let lastErrorCode: string | null = null;
  let nextLineId = 1;
  const lastChatByUser = new Map<number, string>();
  let previousLine: PreviousLine | null = null;

  const getSnapshot = (): EngineSnapshot => ({
    current: active?.line ?? null,
    queue: [...queue],
    isPaused,
    charsRead,
    lastErrorCode,
  });

  const emit = () => deps.onChange(getSnapshot());

  function isRepeat(uid: number, text: string): boolean {
    const previous = lastChatByUser.get(uid);
    if (lastChatByUser.size >= MAX_REMEMBERED_USERS) lastChatByUser.clear();
    lastChatByUser.set(uid, text);
    return previous === text;
  }

  function shouldSkipChat(uid: number, text: string): boolean {
    if (countCharacters(text) > rules.maxLength) return true;
    if (!rules.skipNoise) return false;
    const trimmed = text.trim();
    return isSymbolsOnly(trimmed) || isRepeat(uid, trimmed);
  }

  function continuesPreviousChat(event: LiveEvent): boolean {
    if (!previousLine || previousLine.kind !== "chat") return false;
    if (previousLine.uid !== event.uid || previousLine.user !== event.user) return false;
    const gapMs = event.tsMs - previousLine.tsMs;
    return gapMs >= 0 && gapMs < SAME_SENDER_WINDOW_MS;
  }

  function toLine(event: LiveEvent): SpokenLine | null {
    if (!rules.kinds[event.kind]) return null;
    if (isMutedUser(event.user, event.uid, rules.mutedUsers)) return null;
    if (event.kind === "chat" && shouldSkipChat(event.uid, event.text)) return null;
    if (containsBlockedWord(contentOf(event), rules.blockedWords)) return null;
    const omitName = event.kind === "chat" && (!rules.readChatNames || continuesPreviousChat(event));
    const { text, segments } = deps.formatLine(event, { omitName });
    previousLine = { kind: event.kind, uid: event.uid, user: event.user, tsMs: event.tsMs };
    return { id: nextLineId++, kind: event.kind, text, segments, isPriority: PRIORITY_KINDS.includes(event.kind) };
  }

  function enqueue(line: SpokenLine): void {
    if (!line.isPriority) {
      queue.push(line);
      return;
    }
    const firstPlain = queue.findIndex((queued) => !queued.isPriority);
    const position = firstPlain === -1 ? queue.length : firstPlain;
    queue.splice(position, 0, line);
  }

  function trimQueue(): void {
    const limit = rules.limitQueue ? Math.max(1, rules.queueLimit) : HARD_QUEUE_LIMIT;
    while (queue.length > limit) {
      const oldestPlain = queue.findIndex((queued) => !queued.isPriority);
      queue.splice(oldestPlain === -1 ? 0 : oldestPlain, 1);
    }
  }

  function disarm(line: ActiveLine): void {
    if (line.watchdog !== null) clearTimeout(line.watchdog);
    line.watchdog = null;
  }

  function arm(line: ActiveLine): void {
    disarm(line);
    const limitMs = MAX_LINE_BASE_MS + countCharacters(line.line.text) * MAX_LINE_MS_PER_CHAR;
    line.watchdog = setTimeout(() => {
      if (active !== line) return;
      line.handle.cancel();
      finish(line, { errorCode: STALLED_ERROR });
    }, limitMs);
  }

  function finish(finished: ActiveLine, outcome: SpeakOutcome): void {
    disarm(finished);
    if (isDisposed || active !== finished) return;
    active = null;
    lastErrorCode = outcome.errorCode ?? null;
    startNext();
    emit();
  }

  function startNext(): void {
    if (active || isPaused) return;
    const line = queue.shift();
    if (!line) return;
    const forceSystemVoice = rules.capChars && charsRead >= rules.charCap;
    charsRead += countCharacters(line.text);
    const started: ActiveLine = { line, handle: deps.speak(line, { forceSystemVoice }), watchdog: null };
    active = started;
    arm(started);
    void started.handle.done.then(
      (outcome) => finish(started, outcome),
      () => finish(started, { errorCode: "unexpected" }),
    );
  }

  return {
    handleEvent(event) {
      if (isDisposed) return;
      const line = toLine(event);
      if (!line) return;
      enqueue(line);
      trimQueue();
      startNext();
      emit();
    },

    setRules(next) {
      rules = next;
      trimQueue();
      emit();
    },

    togglePause() {
      isPaused = !isPaused;
      if (isPaused) {
        if (active) disarm(active);
        active?.handle.pause();
      } else if (active) {
        arm(active);
        active.handle.resume();
      } else {
        startNext();
      }
      emit();
    },

    skip() {
      if (!active) return;
      const skipped = active;
      active = null;
      disarm(skipped);
      skipped.handle.cancel();
      startNext();
      emit();
    },

    getSnapshot,

    dispose() {
      isDisposed = true;
      if (active) disarm(active);
      active?.handle.cancel();
      active = null;
      queue = [];
    },
  };
}
