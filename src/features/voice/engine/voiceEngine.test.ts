import { describe, expect, it, vi } from "vitest";
import type { LiveEvent } from "../../../types/liveEvent";
import { DEFAULT_RULES, HARD_QUEUE_LIMIT, type ReadRules } from "../types";
import { formatLine } from "./formatLine";
import { isSymbolsOnly } from "./textRules";
import {
  STALLED_ERROR,
  createVoiceEngine,
  type EngineSnapshot,
  type SpeakOptions,
  type SpeakOutcome,
  type SpokenLine,
} from "./voiceEngine";

const plainLine = (text: string) => ({ text, segments: [{ text, trusted: false }] });

interface SpokenCall {
  line: SpokenLine;
  options: SpeakOptions;
  finish(outcome?: SpeakOutcome): Promise<void>;
  fail(): Promise<void>;
  log: string[];
}

function setup(ruleOverrides: Partial<ReadRules> = {}) {
  const calls: SpokenCall[] = [];
  const snapshots: EngineSnapshot[] = [];
  const rules: ReadRules = { ...DEFAULT_RULES, ...ruleOverrides };
  const engine = createVoiceEngine(
    {
      formatLine: (event) => plainLine("text" in event ? `${event.user}: ${event.text}` : `${event.user} ${event.kind}`),
      speak(line, options) {
        let resolve: (outcome: SpeakOutcome) => void = () => undefined;
        let reject: () => void = () => undefined;
        const done = new Promise<SpeakOutcome>((onResolve, onReject) => {
          resolve = onResolve;
          reject = onReject;
        });
        const log: string[] = [];
        const settle = async (action: () => void) => {
          action();
          await Promise.resolve();
          await Promise.resolve();
        };
        calls.push({
          line,
          options,
          log,
          finish: (outcome = {}) => settle(() => resolve(outcome)),
          fail: () => settle(reject),
        });
        return {
          done,
          cancel: () => log.push("cancel"),
          pause: () => log.push("pause"),
          resume: () => log.push("resume"),
        };
      },
      onChange: (snapshot) => snapshots.push(snapshot),
    },
    rules,
  );
  const spoken = () => calls.map((call) => call.line.text);
  const queued = () => engine.getSnapshot().queue.map((line) => line.text);
  return { engine, calls, snapshots, spoken, queued, rules };
}

let nextEventId = 1;
const base = (user: string, uid: number) => ({ id: nextEventId++, tsMs: 0, user, uid });
const chat = (text: string, user = "ann", uid = 1): LiveEvent => ({ ...base(user, uid), kind: "chat", text });
const gift = (user = "bob", uid = 2): LiveEvent => ({
  ...base(user, uid),
  kind: "gift",
  giftName: "flower",
  count: 1,
  priceCny: 0,
});
const superChat = (text: string): LiveEvent => ({ ...base("cat", 3), kind: "superChat", text, priceCny: 30 });
const guard = (): LiveEvent => ({ ...base("dan", 4), kind: "guard", level: 3, months: 1 });
const enter = (): LiveEvent => ({ ...base("eve", 5), kind: "enter" });
const follow = (): LiveEvent => ({ ...base("fay", 6), kind: "follow" });

describe("what gets read", () => {
  it("reads a chat line straight away and the next one after it finishes", async () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("hello"));
    engine.handleEvent(chat("again", "zed", 9));
    expect(spoken()).toEqual(["ann: hello"]);
    expect(engine.getSnapshot().current?.text).toBe("ann: hello");
    await calls[0].finish();
    expect(spoken()).toEqual(["ann: hello", "zed: again"]);
  });

  it("skips kinds that are switched off", () => {
    const { engine, spoken } = setup();
    engine.handleEvent(enter());
    expect(spoken()).toEqual([]);
    engine.handleEvent(follow());
    expect(spoken()).toEqual(["fay follow"]);
  });

  it("reads every kind that is switched on", () => {
    const kinds = { chat: true, gift: true, superChat: true, guard: true, enter: true, follow: true };
    const { engine, spoken, queued } = setup({ kinds, limitQueue: false });
    [enter(), gift(), superChat("hi"), guard(), follow(), chat("yo")].forEach((event) => engine.handleEvent(event));
    expect([...spoken(), ...queued()]).toHaveLength(6);
  });

  it("skips chat that is only emoji or punctuation", () => {
    const { engine, spoken } = setup();
    ["？？？", "!!!", "😂😂", "[doge][doge]", " 。。 "].forEach((text, index) =>
      engine.handleEvent(chat(text, "user", 100 + index)),
    );
    expect(spoken()).toEqual([]);
  });

  it("keeps digits and mixed text", () => {
    expect(isSymbolsOnly("666")).toBe(false);
    expect(isSymbolsOnly("awsl！")).toBe(false);
    expect(isSymbolsOnly("草")).toBe(false);
  });

  it("skips the same text repeated by the same user in a row", async () => {
    const { engine, calls, spoken } = setup({ limitQueue: false });
    engine.handleEvent(chat("spam"));
    engine.handleEvent(chat("spam"));
    engine.handleEvent(chat("spam", "other", 2));
    engine.handleEvent(chat("different"));
    engine.handleEvent(chat("spam"));
    for (let index = 0; index < 4; index += 1) await calls[index]?.finish();
    expect(spoken()).toEqual(["ann: spam", "other: spam", "ann: different", "ann: spam"]);
  });

  it("reads noise when the rule is off", () => {
    const { engine, spoken } = setup({ skipNoise: false });
    engine.handleEvent(chat("？？？"));
    expect(spoken()).toEqual(["ann: ？？？"]);
  });

  it("skips chat longer than the limit, counted in characters", () => {
    const { engine, spoken } = setup({ maxLength: 5 });
    engine.handleEvent(chat("一二三四五六"));
    expect(spoken()).toEqual([]);
    engine.handleEvent(chat("一二三四五"));
    expect(spoken()).toEqual(["ann: 一二三四五"]);
  });

  it("does not apply the length limit to Super Chats", () => {
    const { engine, spoken } = setup({ maxLength: 3 });
    engine.handleEvent(superChat("a long paid message"));
    expect(spoken()).toEqual(["cat: a long paid message"]);
  });

  it("skips blocked words, ignoring case", () => {
    const { engine, spoken } = setup({ blockedWords: ["BadWord", " "] });
    engine.handleEvent(chat("this has badword inside"));
    engine.handleEvent(superChat("BADWORD"));
    engine.handleEvent(chat("clean"));
    expect(spoken()).toEqual(["ann: clean"]);
  });

  it("skips muted users by name or UID", () => {
    const { engine, spoken } = setup({ mutedUsers: ["Ann", "2"] });
    engine.handleEvent(chat("hi"));
    engine.handleEvent(gift());
    engine.handleEvent(chat("hi", "zed", 9));
    expect(spoken()).toEqual(["zed: hi"]);
  });
});

describe("queue", () => {
  it("reads gifts, Super Chats and guard purchases before waiting chat", () => {
    const { engine, queued } = setup();
    engine.handleEvent(chat("now reading"));
    engine.handleEvent(chat("one", "u1", 11));
    engine.handleEvent(gift());
    engine.handleEvent(chat("two", "u2", 12));
    engine.handleEvent(superChat("paid"));
    engine.handleEvent(guard());
    expect(queued()).toEqual(["bob gift", "cat: paid", "dan guard", "u1: one", "u2: two"]);
  });

  it("drops the oldest plain chat first when the queue is over its limit", () => {
    const { engine, queued } = setup({ queueLimit: 3 });
    engine.handleEvent(chat("now reading"));
    engine.handleEvent(chat("one", "u1", 11));
    engine.handleEvent(gift());
    engine.handleEvent(chat("two", "u2", 12));
    engine.handleEvent(chat("three", "u3", 13));
    expect(queued()).toEqual(["bob gift", "u2: two", "u3: three"]);
    engine.handleEvent(superChat("paid"));
    engine.handleEvent(guard());
    expect(queued()).toEqual(["bob gift", "cat: paid", "dan guard"]);
  });

  it("drops the oldest priority line only when nothing else is left to drop", () => {
    const { engine, queued } = setup({ queueLimit: 2 });
    engine.handleEvent(chat("now reading"));
    engine.handleEvent(gift("g1", 21));
    engine.handleEvent(gift("g2", 22));
    engine.handleEvent(gift("g3", 23));
    expect(queued()).toEqual(["g2 gift", "g3 gift"]);
  });

  it("defaults to five waiting lines", () => {
    const { engine, queued, rules } = setup();
    expect(rules.queueLimit).toBe(5);
    for (let index = 0; index < 10; index += 1) engine.handleEvent(chat(`m${index}`, `u${index}`, 50 + index));
    expect(queued()).toEqual(["u5: m5", "u6: m6", "u7: m7", "u8: m8", "u9: m9"]);
  });

  it("still bounds the queue when the limit is switched off", () => {
    const { engine, queued } = setup({ limitQueue: false });
    for (let index = 0; index < 50; index += 1) engine.handleEvent(chat(`m${index}`, `u${index}`, 50 + index));
    expect(queued()).toHaveLength(HARD_QUEUE_LIMIT);
  });

  it("trims the queue when the rules change", () => {
    const { engine, queued, rules } = setup();
    for (let index = 0; index < 6; index += 1) engine.handleEvent(chat(`m${index}`, `u${index}`, 50 + index));
    engine.setRules({ ...rules, queueLimit: 2 });
    expect(queued()).toEqual(["u4: m4", "u5: m5"]);
  });
});

describe("controls", () => {
  it("pauses the current line and holds the queue until resumed", async () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    engine.togglePause();
    expect(engine.getSnapshot().isPaused).toBe(true);
    expect(calls[0].log).toEqual(["pause"]);
    await calls[0].finish();
    expect(spoken()).toEqual(["ann: one"]);
    engine.togglePause();
    expect(spoken()).toEqual(["ann: one", "u2: two"]);
  });

  it("resumes the paused line instead of starting another", () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    engine.togglePause();
    engine.togglePause();
    expect(calls[0].log).toEqual(["pause", "resume"]);
    expect(spoken()).toEqual(["ann: one"]);
  });

  it("queues new lines while paused", () => {
    const { engine, spoken, queued } = setup();
    engine.togglePause();
    engine.handleEvent(chat("one"));
    expect(spoken()).toEqual([]);
    expect(queued()).toEqual(["ann: one"]);
  });

  it("skips the current line and moves on", async () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    engine.skip();
    expect(calls[0].log).toEqual(["cancel"]);
    expect(spoken()).toEqual(["ann: one", "u2: two"]);
    // A late result from the cancelled line must not disturb the one now playing.
    await calls[0].finish({ errorCode: "network" });
    expect(engine.getSnapshot().current?.text).toBe("u2: two");
    expect(engine.getSnapshot().lastErrorCode).toBeNull();
  });

  it("does nothing when skipping with nothing playing", () => {
    const { engine, snapshots } = setup();
    engine.skip();
    expect(snapshots).toHaveLength(0);
  });

  it("stops everything on dispose", async () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    engine.dispose();
    expect(calls[0].log).toEqual(["cancel"]);
    await calls[0].finish();
    engine.handleEvent(chat("three", "u3", 13));
    expect(spoken()).toEqual(["ann: one"]);
  });
});

describe("counter, cap and errors", () => {
  it("counts the characters of every line it starts", async () => {
    const { engine, calls } = setup();
    engine.handleEvent(chat("你好"));
    expect(engine.getSnapshot().charsRead).toBe("ann: 你好".length);
    engine.handleEvent(gift());
    await calls[0].finish();
    expect(engine.getSnapshot().charsRead).toBe("ann: 你好".length + "bob gift".length);
  });

  it("switches to the system voice once the cap is reached", async () => {
    const { engine, calls } = setup({ capChars: true, charCap: 8 });
    engine.handleEvent(chat("12345"));
    engine.handleEvent(chat("next", "u2", 12));
    await calls[0].finish();
    expect(calls[0].options.forceSystemVoice).toBe(false);
    expect(calls[1].options.forceSystemVoice).toBe(true);
  });

  it("ignores the cap when it is switched off", async () => {
    const { engine, calls } = setup({ capChars: false, charCap: 1 });
    engine.handleEvent(chat("12345"));
    engine.handleEvent(chat("next", "u2", 12));
    await calls[0].finish();
    expect(calls[1].options.forceSystemVoice).toBe(false);
  });

  it("reports the error code of a line read by the fallback voice, then clears it", async () => {
    const { engine, calls } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    await calls[0].finish({ errorCode: "quota" });
    expect(engine.getSnapshot().lastErrorCode).toBe("quota");
    await calls[1].finish();
    expect(engine.getSnapshot().lastErrorCode).toBeNull();
    expect(engine.getSnapshot().current).toBeNull();
  });

  it("keeps going when a speak promise rejects", async () => {
    const { engine, calls, spoken } = setup();
    engine.handleEvent(chat("one"));
    engine.handleEvent(chat("two", "u2", 12));
    await calls[0].fail();
    expect(engine.getSnapshot().lastErrorCode).toBe("unexpected");
    expect(spoken()).toEqual(["ann: one", "u2: two"]);
  });

  it("notifies on every change", () => {
    const { engine, snapshots } = setup();
    engine.handleEvent(chat("one"));
    engine.togglePause();
    expect(snapshots).toHaveLength(2);
    expect(snapshots[1].isPaused).toBe(true);
  });
});

describe("formatLine", () => {
  const translate = (key: string, values: Record<string, string | number> = {}) =>
    `${key}|${Object.values(values).join(",")}`;

  it("uses one template per kind", () => {
    expect(formatLine(chat("hi"), translate).text).toBe("templates.chat|ann,hi");
    expect(formatLine(gift(), translate).text).toBe("templates.gift|bob,flower,1");
    expect(formatLine(superChat("yo"), translate).text).toBe("templates.superChat|cat,yo");
    expect(formatLine(enter(), translate).text).toBe("templates.enter|eve");
    expect(formatLine(follow(), translate).text).toBe("templates.follow|fay");
  });

  it("marks the sentence as the streamer's and what fills it as a viewer's", () => {
    const sentence = (key: string) => (key === "templates.gift" ? "thanks {user} for {count} {giftName}" : key);
    expect(formatLine(gift(), sentence).segments).toEqual([
      { text: "thanks ", trusted: true },
      { text: "bob", trusted: false },
      { text: " for ", trusted: true },
      { text: "1", trusted: false },
      { text: " ", trusted: true },
      { text: "flower", trusted: false },
    ]);
  });

  it("uses the streamer's own sentence and keeps its markup out of the shown text", () => {
    const templates = { gift: "{user} (laughs) sent <#0.5#>{giftName}" };
    const line = formatLine(gift(), translate, { templates });
    expect(line.text).toBe("bob sent flower");
    expect(line.segments[1]).toEqual({ text: " (laughs) sent <#0.5#>", trusted: true });
    expect(formatLine(gift(), translate, { templates: { gift: "  " } }).text).toBe("templates.gift|bob,flower,1");
  });

  it("never trusts markup that arrives inside a viewer's name", () => {
    const evil: LiveEvent = { ...gift("<#99#>(burps)", 2) };
    const line = formatLine(evil, translate, { templates: { gift: "thanks {user}" } });
    expect(line.segments).toEqual([
      { text: "thanks ", trusted: true },
      { text: "<#99#>(burps)", trusted: false },
    ]);
  });

  it("names the guard level and falls back to captain", () => {
    expect(formatLine(guard(), translate).text).toBe("templates.guard|dan,guardLevels.3|");
    const unknown: LiveEvent = { ...base("dan", 4), kind: "guard", level: 9, months: 1 };
    expect(formatLine(unknown, translate).text).toBe("templates.guard|dan,guardLevels.3|");
  });
});

describe("a line that never finishes", () => {
  it("is ended after its time limit so the queue keeps moving", async () => {
    vi.useFakeTimers();
    try {
      const { engine, calls, spoken } = setup();
      engine.handleEvent(chat("stuck"));
      engine.handleEvent(chat("next", "zed", 9));
      await vi.advanceTimersByTimeAsync(29_000);
      expect(spoken()).toEqual(["ann: stuck"]);
      await vi.advanceTimersByTimeAsync(10_000);
      expect(calls[0].log).toEqual(["cancel"]);
      expect(spoken()).toEqual(["ann: stuck", "zed: next"]);
      expect(engine.getSnapshot().lastErrorCode).toBe(STALLED_ERROR);
    } finally {
      vi.useRealTimers();
    }
  });

  it("is not ended while read-aloud is paused", async () => {
    vi.useFakeTimers();
    try {
      const { engine, calls } = setup();
      engine.handleEvent(chat("held"));
      engine.togglePause();
      await vi.advanceTimersByTimeAsync(120_000);
      expect(calls[0].log).toEqual(["pause"]);
      expect(engine.getSnapshot().current?.text).toBe("ann: held");
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("who sent a chat line", () => {
  function setupWithNames(ruleOverrides: Partial<ReadRules> = {}) {
    const spoken: string[] = [];
    const engine = createVoiceEngine(
      {
        formatLine: (event, options) =>
          plainLine(event.kind === "chat" ? (options.omitName ? event.text : `${event.user}: ${event.text}`) : event.kind),
        speak(line) {
          spoken.push(line.text);
          return { done: Promise.resolve({}), cancel: () => undefined, pause: () => undefined, resume: () => undefined };
        },
        onChange: () => undefined,
      },
      { ...DEFAULT_RULES, limitQueue: false, ...ruleOverrides },
    );
    const all = () => [...spoken, ...engine.getSnapshot().queue.map((line) => line.text)];
    return { engine, all };
  }
  const chatAt = (tsMs: number, text: string, user = "ann", uid = 1): LiveEvent => ({ ...chat(text, user, uid), tsMs });

  it("is not repeated for the same person's next line within five seconds", () => {
    const { engine, all } = setupWithNames();
    engine.handleEvent(chatAt(1000, "one"));
    engine.handleEvent(chatAt(5999, "two"));
    engine.handleEvent(chatAt(11000, "three"));
    expect(all()).toEqual(["ann: one", "two", "ann: three"]);
  });

  it("is said again when someone else, or another kind of event, came in between", () => {
    const { engine, all } = setupWithNames();
    engine.handleEvent(chatAt(1000, "one"));
    engine.handleEvent(chatAt(2000, "hi", "bob", 2));
    engine.handleEvent(chatAt(3000, "two"));
    engine.handleEvent({ ...follow(), tsMs: 3500 });
    engine.handleEvent(chatAt(4000, "three"));
    expect(all()).toEqual(["ann: one", "bob: hi", "ann: two", "follow", "ann: three"]);
  });

  it("is never said when the rule is switched off", () => {
    const { engine, all } = setupWithNames({ readChatNames: false });
    engine.handleEvent(chatAt(1000, "one"));
    engine.handleEvent(chatAt(60000, "two", "bob", 2));
    expect(all()).toEqual(["one", "two"]);
  });
});
