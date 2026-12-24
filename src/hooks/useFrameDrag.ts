import { useCallback, useRef, type PointerEvent } from "react";
import type { Place } from "../services/broadcast";
import {
  movePlace,
  NO_GUIDES,
  resizePlace,
  snapMove,
  snapResize,
  type Corner,
  type Guides,
  type Snapped,
} from "../utils/placement";
import { isWidget, placeItem, type SceneItem } from "../utils/scenes";
import { useSceneEditor } from "./useSceneEditor";

const SNAP_PIXELS = 8;
/** Less than this is a click with an unsteady hand. */
const DRAG_FROM_PIXELS = 3;

interface Drag {
  x: number;
  y: number;
  item: SceneItem;
  box: Place;
  others: Place[];
  /** Null moves the whole item. */
  corner: Corner | null;
  gesture: string;
  isMoving: boolean;
}

interface FrameDrag {
  begin: (event: PointerEvent<HTMLElement>, item: SceneItem, box: Place, others: Place[], corner: Corner | null) => void;
  follow: (event: PointerEvent<HTMLElement>) => void;
  end: () => void;
}

/** Moves and resizes items in the preview. Holding Alt turns snapping off. */
export function useFrameDrag(onGuides: (guides: Guides) => void): FrameDrag {
  const dragRef = useRef<Drag | null>(null);
  const { change } = useSceneEditor();

  const begin = useCallback<FrameDrag["begin"]>((event, item, box, others, corner) => {
    if (event.button !== 0 || item.isLocked) return;
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    const gesture = `drag ${crypto.randomUUID()}`;
    dragRef.current = { x: event.clientX, y: event.clientY, item, box, others, corner, gesture, isMoving: false };
  }, []);

  const follow = useCallback<FrameDrag["follow"]>(
    (event) => {
      const drag = dragRef.current;
      const picture = event.currentTarget.closest("[data-picture]")?.getBoundingClientRect();
      if (!drag || !picture) return;
      const [moved, risen] = [event.clientX - drag.x, event.clientY - drag.y];
      drag.isMoving ||= Math.hypot(moved, risen) >= DRAG_FROM_PIXELS;
      if (!drag.isMoving) return;
      const [dx, dy] = [moved / picture.width, risen / picture.height];
      const range = { x: SNAP_PIXELS / picture.width, y: SNAP_PIXELS / picture.height };
      const { item, box, others, corner } = drag;
      const keepsShape = !isWidget(item.content);
      const wanted = corner ? resizePlace(box, corner, dx, dy, keepsShape) : movePlace(box, dx, dy);
      let snapped: Snapped = { place: wanted, guides: NO_GUIDES };
      if (!event.altKey) {
        snapped = corner ? snapResize(wanted, corner, others, range, keepsShape) : snapMove(wanted, others, range);
      }
      onGuides(snapped.guides);
      change(item.id, placeItem(item, box, snapped.place), drag.gesture);
    },
    [change, onGuides],
  );

  const end = useCallback(() => {
    dragRef.current = null;
    onGuides(NO_GUIDES);
  }, [onGuides]);

  return { begin, follow, end };
}
