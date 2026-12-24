import { useCallback, useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { useSceneStore } from "../stores/sceneStore";
import { useSessionStore } from "../stores/sessionStore";
import {
  addItem,
  changeItem,
  currentScene,
  editCurrent,
  removeItem,
  shiftItem,
  type ItemContent,
  type Scene,
  type SceneItem,
} from "../utils/scenes";

const NO_ITEMS: SceneItem[] = [];

/** The scene on air. Null until the scenes are loaded. */
export function useCurrentScene(): Scene | null {
  return useSceneStore(({ book }) => (book ? currentScene(book) : null));
}

export function useSelectedItem(): SceneItem | null {
  const selectedId = useSceneStore((state) => state.selectedId);
  const items = useCurrentScene()?.items ?? NO_ITEMS;
  return items.find((item) => item.id === selectedId) ?? null;
}

interface SceneEditor {
  add: (content: ItemContent, handle?: number) => void;
  change: (id: string, patch: Partial<SceneItem>, gesture?: string) => void;
  /** Shows something else in the same place. */
  replace: (id: string, content: ItemContent, handle?: number) => void;
  shift: (id: string, by: 1 | -1) => void;
  /** Asks first while live. */
  remove: (id: string) => void;
  confirmRemoval: (id: string) => void;
}

/** Changes to the scene on air. */
export function useSceneEditor(): SceneEditor {
  const edit = useSceneStore((state) => state.edit);
  const select = useSceneStore((state) => state.select);
  const setHandle = useSceneStore((state) => state.setHandle);
  const askToRemove = useSceneStore((state) => state.askToRemove);

  const add = useCallback<SceneEditor["add"]>(
    (content, handle) => {
      const { book } = useSceneStore.getState();
      if (!book) return;
      const { scene, id } = addItem(currentScene(book), content);
      if (handle !== undefined) setHandle(id, handle);
      edit((before) => editCurrent(before, () => scene));
      select(id);
    },
    [edit, select, setHandle],
  );
  const change = useCallback<SceneEditor["change"]>(
    (id, patch, gesture) => edit((book) => editCurrent(book, (scene) => changeItem(scene, id, patch)), gesture),
    [edit],
  );
  const replace = useCallback<SceneEditor["replace"]>(
    (id, content, handle) => {
      setHandle(id, handle ?? null);
      change(id, { content });
      select(id);
    },
    [change, select, setHandle],
  );
  const shift = useCallback<SceneEditor["shift"]>(
    (id, by) => edit((book) => editCurrent(book, (scene) => shiftItem(scene, id, by))),
    [edit],
  );
  const confirmRemoval = useCallback<SceneEditor["confirmRemoval"]>(
    (id) => edit((book) => editCurrent(book, (scene) => removeItem(scene, id))),
    [edit],
  );
  const remove = useCallback<SceneEditor["remove"]>(
    (id) => (useSessionStore.getState().isLive ? askToRemove(id) : confirmRemoval(id)),
    [askToRemove, confirmRemoval],
  );
  return { add, change, replace, shift, remove, confirmRemoval };
}

function nameOf({ content }: SceneItem, t: TFunction<"broadcast">): string {
  switch (content.kind) {
    case "capture":
      return content.choice.kind === "window" ? content.choice.title : t("picture.wholeScreen");
    case "image":
      return content.name;
    case "text":
      return content.caption.text.trim().replaceAll("\n", " ") || t("sources.emptyText");
    default:
      return t(`widgets.${content.kind}.title`);
  }
}

/** What an item is called in lists and on its frame. */
export function useItemName(): (item: SceneItem) => string {
  const { t } = useTranslation("broadcast");
  return useMemo(() => (item) => nameOf(item, t), [t]);
}
