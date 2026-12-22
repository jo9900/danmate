import type { LiveEvent, LiveEventKind } from "../../../types/liveEvent";
import { HARD_QUEUE_LIMIT, type ReadRules } from "../types";
import { containsBlockedWord, countCharacters, isMutedUser, isSymbolsOnly } from "./textRules";

export interface SpokenLine {
  id: number;
  kind: LiveEventKind;
  text: string;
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
  formatLine(event: LiveEvent): string;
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
}

const PRIORITY_KINDS: readonly LiveEventKind[] = ["gift", "superChat", "guard"];
const MAX_REMEMBERED_USERS = 500;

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

  function toLine(event: LiveEvent): SpokenLine | null {
    if (!rules.kinds[event.kind]) return null;
    if (isMutedUser(event.user, event.uid, rules.mutedUsers)) return null;
    if (event.kind === "chat" && shouldSkipChat(event.uid, event.text)) return null;
    if (containsBlockedWord(contentOf(event), rules.blockedWords)) return null;
    const text = deps.formatLine(event);
    return { id: nextLineId++, kind: event.kind, text, isPriority: PRIORITY_KINDS.includes(event.kind) };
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

  function finish(finished: ActiveLine, outcome: SpeakOutcome): void {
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
    const started: ActiveLine = { line, handle: deps.speak(line, { forceSystemVoice }) };
    active = started;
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
        active?.handle.pause();
      } else if (active) {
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
      skipped.handle.cancel();
      startNext();
      emit();
    },

    getSnapshot,

    dispose() {
      isDisposed = true;
      active?.handle.cancel();
      active = null;
      queue = [];
    },
  };
}
