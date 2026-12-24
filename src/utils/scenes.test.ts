import { describe, expect, it } from "vitest";
import { WHOLE } from "./placement";
import {
  addItem,
  boxOf,
  copyScene,
  createBook,
  createScene,
  createText,
  currentScene,
  findFreeName,
  hasPicture,
  imageFiles,
  insertAfter,
  placeItem,
  removeScene,
  shiftItem,
  toSceneChoice,
  type Scene,
} from "./scenes";

const GAME = { kind: "window", program: "game.exe", title: "Game" } as const;
const CAPTURE = { kind: "capture", choice: GAME } as const;
const kindsOf = (scene: Scene) => scene.items.map((item) => item.content.kind);

describe("the first scene", () => {
  it("keeps the picture and the widgets from before", () => {
    const place = { x: 0.1, y: 0.2, width: 0.3, height: 0.4 };
    const book = createBook("Scene 1", GAME, {
      fontSize: 40,
      chat: { isOn: true, ...place },
      alerts: { isOn: false, ...place },
      goal: { isOn: true, ...place },
    });
    const scene = currentScene(book);
    expect(kindsOf(scene)).toEqual(["capture", "chat", "goal", "alerts"]);
    expect(scene.items[0].place).toEqual(WHOLE);
    expect(scene.items[1]).toMatchObject({ place, isHidden: false, content: { fontSize: 40 } });
    expect(scene.items[3].isHidden).toBe(true);
  });

  it("asks for a picture on a new computer", () => {
    expect(hasPicture(currentScene(createBook("Scene 1", null, null)))).toBe(false);
  });
});

describe("items", () => {
  it("puts windows behind chat and everything else in front", () => {
    const first = addItem(createScene("a"), CAPTURE).scene;
    const second = addItem(first, { kind: "capture", choice: { kind: "screen", name: "s" } }).scene;
    const third = addItem(second, createText("hi")).scene;
    expect(kindsOf(third)).toEqual(["capture", "capture", "chat", "alerts", "text"]);
    expect(third.items[0].place).toEqual(WHOLE);
    expect(third.items[1].place.width).toBeLessThan(0.5);
  });

  it("changes the order one step at a time and stops at the ends", () => {
    const scene = createScene("a");
    const [back] = scene.items;
    const moved = shiftItem(scene, back.id, 1);
    expect(kindsOf(moved)).toEqual(["alerts", "chat"]);
    expect(kindsOf(shiftItem(moved, back.id, 1))).toEqual(["alerts", "chat"]);
  });

  it("covers what its own shape covers", () => {
    const { scene, id } = addItem(createScene("a"), CAPTURE);
    const item = scene.items.find((other) => other.id === id);
    if (!item) throw new Error("missing");
    expect(boxOf(item, { id, state: "showing", width: 1024, height: 768 }).width).toBeCloseTo(0.75);
    expect(boxOf(item, undefined)).toEqual(WHOLE);
  });

  it("grows the letters of a text with its frame", () => {
    const { scene, id } = addItem(createScene("a"), createText("hi"));
    const text = scene.items.find((item) => item.id === id);
    if (!text) throw new Error("missing");
    const from = { x: 0, y: 0, width: 0.2, height: 0.1 };
    const next = placeItem(text, from, { ...from, width: 0.4, height: 0.2 });
    expect(next.content).toMatchObject({ caption: { fontSize: 144 } });
  });

  it("sends only what is visible, with the picked window", () => {
    const { scene, id } = addItem(createScene("a"), CAPTURE);
    const hidden = { ...scene, items: scene.items.map((item) => ({ ...item, isHidden: item.id !== id })) };
    const { items } = toSceneChoice(addItem(hidden, createText("  ")).scene, { [id]: 7 });
    expect(items).toEqual([{ id, place: WHOLE, content: { kind: "capture", choice: { ...GAME, handle: 7 } } }]);
  });
});

describe("scenes", () => {
  it("copies with new ids and removes all but the last", () => {
    const book = createBook("Scene 1", GAME, null);
    const { scene, origins } = copyScene(currentScene(book), "Copy");
    expect(origins.get(scene.items[0].id)).toBe(currentScene(book).items[0].id);
    const two = insertAfter(book, book.currentId, scene);
    const one = removeScene(two, book.currentId);
    expect(one).toMatchObject({ currentId: scene.id, scenes: [{ name: "Copy" }] });
    expect(removeScene(one, scene.id)).toBe(one);
  });

  it("finds free names and used pictures", () => {
    const book = createBook("Scene 2", null, null);
    expect(findFreeName(book, (number) => `Scene ${number}`)).toBe("Scene 3");
    const image = { kind: "image", file: "1.png", name: "a.png" } as const;
    const scene = addItem(addItem(createScene("b"), image).scene, image).scene;
    expect(imageFiles(insertAfter(book, book.currentId, scene))).toEqual(["1.png"]);
  });
});
