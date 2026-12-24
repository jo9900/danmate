import { beforeEach, describe, expect, it, vi } from "vitest";
import { addScene, createScene, renameScene } from "../utils/scenes";
import { useSceneStore } from "./sceneStore";
import { useSessionStore } from "./sessionStore";

const settings = vi.hoisted(() => ({ values: {} as Record<string, unknown>, cleaned: [] as string[][] }));
vi.mock("../services/settings", () => ({
  readSetting: (key: string, fallback: unknown) => Promise.resolve(settings.values[key] ?? fallback),
  writeSetting: (key: string, value: unknown) => {
    settings.values[key] = value;
    return Promise.resolve();
  },
}));
vi.mock("../services/broadcast", () => ({
  cleanBroadcastImages: (used: string[]) => {
    settings.cleaned.push(used);
    return Promise.resolve();
  },
}));

const book = () => {
  const current = useSceneStore.getState().book;
  if (!current) throw new Error("not loaded");
  return current;
};
const names = () => book().scenes.map((scene) => scene.name);

describe("scenes", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("window", globalThis);
    settings.values = {};
    useSessionStore.setState({ isLive: false });
    const first = createScene("One");
    useSceneStore.setState({ book: { scenes: [first], currentId: first.id }, past: [], future: [] });
  });

  it("saves shortly after the last change", () => {
    const { edit } = useSceneStore.getState();
    edit((before) => addScene(before, createScene("Two")));
    expect(settings.values).toEqual({});
    vi.runAllTimers();
    expect(settings.values["broadcast.scenes"]).toEqual(book());
  });

  it("undoes one gesture as a whole", () => {
    const { edit, undo, redo } = useSceneStore.getState();
    const rename = (name: string) => edit((before) => renameScene(before, before.currentId, name), "typing");
    rename("A");
    rename("AB");
    undo();
    expect(names()).toEqual(["One"]);
    redo();
    expect(names()).toEqual(["AB"]);
  });

  it("never takes the scene on air away by undoing", () => {
    const { edit, undo, switchTo } = useSceneStore.getState();
    const second = createScene("Two");
    edit((before) => addScene(before, second));
    switchTo(second.id);
    useSessionStore.setState({ isLive: true });
    undo();
    expect(names()).toEqual(["One", "Two"]);
    useSessionStore.setState({ isLive: false });
    undo();
    expect(names()).toEqual(["One"]);
  });
});
