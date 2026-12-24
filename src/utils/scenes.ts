import type { Caption, PartStatus, PictureChoice, Place, SceneChoice } from "../services/broadcast";
import type { PictureLayout, SavedPicture } from "./broadcast";
import { fitPlace, holdText, WHOLE, type Size } from "./placement";

export type WidgetKind = "chat" | "alerts" | "goal";
export const WIDGET_KINDS: readonly WidgetKind[] = ["chat", "alerts", "goal"];

export type ItemContent =
  | { kind: "capture"; choice: SavedPicture }
  /** `file` is the program's own copy, `name` what the original was called. */
  | { kind: "image"; file: string; name: string }
  | { kind: "text"; caption: Caption }
  | { kind: WidgetKind; fontSize: number };

export interface SceneItem {
  id: string;
  place: Place;
  isHidden: boolean;
  isLocked: boolean;
  content: ItemContent;
}

export interface Scene {
  id: string;
  name: string;
  /** The one at the back first. */
  items: SceneItem[];
}

export interface SceneBook {
  scenes: Scene[];
  currentId: string;
}

export const FONT_RANGE = { min: 18, max: 56 } as const;
export const TEXT_RANGE = { min: 20, max: 300 } as const;
const DEFAULT_FONT_SIZE = 30;

const WIDGET_PLACES: Record<WidgetKind, Place> = {
  chat: { x: 0.72, y: 0.32, width: 0.26, height: 0.5 },
  alerts: { x: 0.3, y: 0.05, width: 0.4, height: 0.24 },
  goal: { x: 0.02, y: 0.86, width: 0.4, height: 0.12 },
};
const SECOND_CAPTURE: Place = { x: 0.02, y: 0.6, width: 0.38, height: 0.38 };
const IMAGE_PLACE: Place = { x: 0.35, y: 0.35, width: 0.3, height: 0.3 };
const TEXT_PLACE: Place = { x: 0.25, y: 0.42, width: 0.5, height: 0.16 };

const DEFAULT_CAPTION: Omit<Caption, "text"> = {
  fontSize: 72,
  color: [255, 255, 255],
  isBold: true,
  hasBacking: false,
  alignment: "center",
};

export const isWidget = (content: ItemContent): content is Extract<ItemContent, { kind: WidgetKind }> =>
  "fontSize" in content;

function createItem(content: ItemContent, place: Place, isHidden = false): SceneItem {
  return { id: crypto.randomUUID(), place, isHidden, isLocked: false, content };
}

export function createScene(name: string): Scene {
  const items = WIDGET_KINDS.filter((kind) => kind !== "goal").map((kind) =>
    createItem({ kind, fontSize: DEFAULT_FONT_SIZE }, WIDGET_PLACES[kind]),
  );
  return { id: crypto.randomUUID(), name, items };
}

/** The first scene, from what was saved before there were scenes. */
export function createBook(name: string, picture: SavedPicture | null, layout: PictureLayout | null): SceneBook {
  const scene = createScene(name);
  if (layout) {
    scene.items = (["chat", "goal", "alerts"] as const).map((kind) => {
      const { isOn, ...place } = layout[kind];
      return createItem({ kind, fontSize: layout.fontSize }, place, !isOn);
    });
  }
  if (picture) scene.items.unshift(createItem({ kind: "capture", choice: picture }, WHOLE));
  return { scenes: [scene], currentId: scene.id };
}

export function currentScene(book: SceneBook): Scene {
  return book.scenes.find((scene) => scene.id === book.currentId) ?? book.scenes[0];
}

export type SceneEdit = (scene: Scene) => Scene;

export function editCurrent(book: SceneBook, edit: SceneEdit): SceneBook {
  const { id } = currentScene(book);
  return { ...book, scenes: book.scenes.map((scene) => (scene.id === id ? edit(scene) : scene)) };
}

export function changeItem(scene: Scene, id: string, patch: Partial<SceneItem>): Scene {
  return { ...scene, items: scene.items.map((item) => (item.id === id ? { ...item, ...patch } : item)) };
}

export function removeItem(scene: Scene, id: string): Scene {
  return { ...scene, items: scene.items.filter((item) => item.id !== id) };
}

/** Swaps places with the next one towards the front (1) or the back (-1). */
export function shiftItem(scene: Scene, id: string, by: 1 | -1): Scene {
  return { ...scene, items: shift(scene.items, id, by) };
}

function shift<T extends { id: string }>(list: readonly T[], id: string, by: 1 | -1): T[] {
  const from = list.findIndex((entry) => entry.id === id);
  const to = from + by;
  const next = [...list];
  if (from < 0 || to < 0 || to >= list.length) return next;
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

const isCapture = (item: SceneItem) => item.content.kind === "capture";

/** The place and position a new item gets. Windows go behind chat, pictures and texts, all else to the front. */
export function addItem(scene: Scene, content: ItemContent): { scene: Scene; id: string } {
  if (content.kind !== "capture") {
    const places = { image: IMAGE_PLACE, text: TEXT_PLACE, ...WIDGET_PLACES };
    const item = createItem(content, places[content.kind]);
    return { scene: { ...scene, items: [...scene.items, item] }, id: item.id };
  }
  const last = scene.items.findLastIndex(isCapture);
  const item = createItem(content, last < 0 ? WHOLE : SECOND_CAPTURE);
  return { scene: { ...scene, items: scene.items.toSpliced(last + 1, 0, item) }, id: item.id };
}

export const createText = (text: string): ItemContent => ({ kind: "text", caption: { ...DEFAULT_CAPTION, text } });
export const createWidget = (kind: WidgetKind): ItemContent => ({ kind, fontSize: DEFAULT_FONT_SIZE });

/** Whether the audience has something to look at besides chat and alerts. */
export function hasPicture(scene: Scene): boolean {
  return scene.items.some((item) => !item.isHidden && !isWidget(item.content));
}

export function addScene(book: SceneBook, scene: Scene): SceneBook {
  return { scenes: [...book.scenes, scene], currentId: book.currentId };
}

/** A copy with ids of its own. `origins` tells which item each one was copied from. */
export function copyScene(scene: Scene, name: string): { scene: Scene; origins: Map<string, string> } {
  const origins = new Map<string, string>();
  const items = scene.items.map((item) => {
    const copy = { ...item, id: crypto.randomUUID() };
    origins.set(copy.id, item.id);
    return copy;
  });
  return { scene: { id: crypto.randomUUID(), name, items }, origins };
}

export function insertAfter(book: SceneBook, id: string, scene: Scene): SceneBook {
  const at = book.scenes.findIndex((other) => other.id === id);
  return { ...book, scenes: book.scenes.toSpliced(at + 1, 0, scene) };
}

export function renameScene(book: SceneBook, id: string, name: string): SceneBook {
  return { ...book, scenes: book.scenes.map((scene) => (scene.id === id ? { ...scene, name } : scene)) };
}

export function shiftScene(book: SceneBook, id: string, by: 1 | -1): SceneBook {
  return { ...book, scenes: shift(book.scenes, id, by) };
}

/** One scene always stays. */
export function removeScene(book: SceneBook, id: string): SceneBook {
  const at = book.scenes.findIndex((scene) => scene.id === id);
  if (at < 0 || book.scenes.length === 1) return book;
  const scenes = book.scenes.filter((scene) => scene.id !== id);
  return { scenes, currentId: id === book.currentId ? scenes[Math.min(at, scenes.length - 1)].id : book.currentId };
}

/** The first "name number" that is still free. */
export function findFreeName(book: SceneBook, nameOf: (number: number) => string): string {
  const isTaken = (name: string) => book.scenes.some((scene) => scene.name === name);
  let number = book.scenes.length + 1;
  while (isTaken(nameOf(number))) number += 1;
  return nameOf(number);
}

export function imageFiles(book: SceneBook): string[] {
  const contents = book.scenes.flatMap((scene) => scene.items.map((item) => item.content));
  return [...new Set(contents.flatMap((content) => (content.kind === "image" ? [content.file] : [])))];
}

/** The area an item really covers. `part` tells the size of windows, pictures and texts once it is known. */
export function boxOf(item: SceneItem, part: PartStatus | undefined): Place {
  const size: Size | null = part && part.width > 0 && part.height > 0 ? part : null;
  if (!size || isWidget(item.content)) return item.place;
  return item.content.kind === "text"
    ? holdText(item.place, item.content.caption, size)
    : fitPlace(item.place, size);
}

/** Puts an item where its frame was dragged to. The letters of a text grow with it. */
export function placeItem(item: SceneItem, from: Place, to: Place): SceneItem {
  if (item.content.kind !== "text") return { ...item, place: to };
  const { caption } = item.content;
  const fontSize = Math.max(TEXT_RANGE.min, Math.min(TEXT_RANGE.max, caption.fontSize * (to.width / from.width)));
  return { ...item, place: to, content: { kind: "text", caption: { ...caption, fontSize } } };
}

function toPictureChoice(choice: SavedPicture, handle: number | undefined): PictureChoice {
  return choice.kind === "window" ? { ...choice, handle: handle ?? null } : choice;
}

/** What the backend draws: visible items only. `handles` are those of windows picked in this run, by item. */
export function toSceneChoice(scene: Scene, handles: Readonly<Record<string, number>>): SceneChoice {
  const items = scene.items
    .filter(({ isHidden, content }) => !isHidden && (content.kind !== "text" || content.caption.text.trim() !== ""))
    .map(({ id, place, content }) => ({
      id,
      place,
      content:
        content.kind === "capture"
          ? { kind: content.kind, choice: toPictureChoice(content.choice, handles[id]) }
          : content,
    }));
  return { id: scene.id, items };
}
