import { create } from "zustand";
import { cleanBroadcastImages } from "../services/broadcast";
import { readSetting, writeSetting } from "../services/settings";
import type { PictureLayout, SavedPicture } from "../utils/broadcast";
import { createBook, currentScene, imageFiles, type SceneBook } from "../utils/scenes";
import { useSessionStore } from "./sessionStore";
import { SETTING_KEYS } from "./settingKeys";

const MOST_STEPS = 100;
/** A drag changes the scenes many times a second. */
const SAVE_AFTER_MS = 250;

interface SceneStore {
  /** Null until loaded. */
  book: SceneBook | null;
  past: SceneBook[];
  future: SceneBook[];
  selectedId: string | null;
  /** The item somebody wants to delete while live, until they confirm. */
  askedId: string | null;
  /** Windows picked in this run, by item. Handles are only good until the window closes. */
  handles: Record<string, number>;
  load: (firstName: string) => Promise<void>;
  /** Changes with the same `gesture` right after each other are undone together. */
  edit: (change: (book: SceneBook) => SceneBook, gesture?: string) => void;
  undo: () => void;
  redo: () => void;
  switchTo: (sceneId: string) => void;
  select: (itemId: string | null) => void;
  askToRemove: (itemId: string | null) => void;
  setHandle: (itemId: string, handle: number | null) => void;
}

let lastGesture: string | undefined;
let saveTimer: number | undefined;
let loading: Promise<void> | null = null;

function save(book: SceneBook): void {
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    void writeSetting(SETTING_KEYS.broadcastScenes, book).catch(() => undefined);
  }, SAVE_AFTER_MS);
}

async function readBook(firstName: string): Promise<SceneBook> {
  const saved = await readSetting<SceneBook | null>(SETTING_KEYS.broadcastScenes, null);
  if (saved && saved.scenes.length > 0) {
    // Copies of deleted pictures stay until now, so that a deletion can be undone.
    void cleanBroadcastImages(imageFiles(saved)).catch(() => undefined);
    return saved;
  }
  const picture = await readSetting<SavedPicture | null>(SETTING_KEYS.broadcastPicture, null);
  const layout = await readSetting<PictureLayout | null>(SETTING_KEYS.broadcastLayout, null);
  const book = createBook(firstName, picture, layout);
  save(book);
  return book;
}

/**
 * Undoing goes back to the scene that was changed, so that the change can be seen. While live the scene on air
 * stays on, and a step that would take it away is not possible (null).
 */
function stepTo(book: SceneBook, currentId: string): SceneBook | null {
  if (!useSessionStore.getState().isLive) return book;
  return book.scenes.some((scene) => scene.id === currentId) ? { ...book, currentId } : null;
}

/** All scenes with their contents, saved after every change. */
export const useSceneStore = create<SceneStore>((set, get) => {
  const show = (book: SceneBook, steps: Pick<SceneStore, "past" | "future">) => {
    const isThere = currentScene(book).items.some((item) => item.id === get().selectedId);
    set({ book, ...steps, askedId: null, ...(isThere ? {} : { selectedId: null }) });
    save(book);
  };

  return {
    book: null,
    past: [],
    future: [],
    selectedId: null,
    askedId: null,
    handles: {},
    load: (firstName) => {
      if (get().book) return Promise.resolve();
      loading ??= readBook(firstName)
        // Without readable settings the app still works, it only forgets.
        .catch(() => createBook(firstName, null, null))
        .then((book) => set({ book }));
      return loading;
    },
    edit: (change, gesture) => {
      const { book, past } = get();
      if (!book) return;
      const next = change(book);
      if (next === book) return;
      const isSameGesture = gesture !== undefined && gesture === lastGesture;
      lastGesture = gesture;
      show(next, { past: isSameGesture ? past : [...past, book].slice(-MOST_STEPS), future: [] });
    },
    undo: () => {
      const { book, past, future } = get();
      const last = past.at(-1);
      const before = book && last && stepTo(last, book.currentId);
      if (!before) return;
      lastGesture = undefined;
      show(before, { past: past.slice(0, -1), future: [...future, book] });
    },
    redo: () => {
      const { book, past, future } = get();
      const last = future.at(-1);
      const after = book && last && stepTo(last, book.currentId);
      if (!after) return;
      lastGesture = undefined;
      show(after, { past: [...past, book], future: future.slice(0, -1) });
    },
    switchTo: (sceneId) => {
      const { book } = get();
      if (!book || book.currentId === sceneId) return;
      const next = { ...book, currentId: sceneId };
      lastGesture = undefined;
      set({ book: next, selectedId: null, askedId: null });
      save(next);
    },
    select: (selectedId) => set({ selectedId, askedId: null }),
    askToRemove: (askedId) => set(askedId ? { askedId, selectedId: askedId } : { askedId }),
    setHandle: (itemId, handle) =>
      set(({ handles }) => {
        const { [itemId]: _, ...others } = handles;
        return { handles: handle === null ? others : { ...others, [itemId]: handle } };
      }),
  };
});
