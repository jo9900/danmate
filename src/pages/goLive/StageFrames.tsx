import { useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { useShallow } from "zustand/react/shallow";
import { useFrameDrag } from "../../hooks/useFrameDrag";
import { useCurrentScene, useItemName, useSceneEditor } from "../../hooks/useSceneEditor";
import type { Place } from "../../services/broadcast";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { useSceneStore } from "../../stores/sceneStore";
import { CORNERS, movePlace, NO_GUIDES, PIXEL, type Guides } from "../../utils/placement";
import { boxOf, isWidget, placeItem, type SceneItem } from "../../utils/scenes";
import styles from "./StageFrames.module.css";

const LARGE_STEP = 10;
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

// Places are continuous values, so they reach the stylesheet as custom properties.
interface PlaceVariables extends CSSProperties {
  "--x": number;
  "--y": number;
  "--width": number;
  "--height": number;
}
const toVariables = ({ x, y, width, height }: Place): PlaceVariables => ({
  "--x": x,
  "--y": y,
  "--width": width,
  "--height": height,
});

interface GuideVariables extends CSSProperties {
  "--at": number;
}
const toGuide = (at: number): GuideVariables => ({ "--at": at });

interface StageFramesProps {
  /** Shows where chat and alerts will be, which are often empty. */
  showsOutlines: boolean;
  onSelect: () => void;
}

/** Frames over the preview: click to select, drag to move, drag a corner to resize. */
export function StageFrames({ showsOutlines, onSelect }: StageFramesProps) {
  const { t } = useTranslation("broadcast");
  const nameOf = useItemName();
  const scene = useCurrentScene();
  const parts = useBroadcastStore(useShallow((state) => state.status?.parts ?? []));
  const selectedId = useSceneStore((state) => state.selectedId);
  const select = useSceneStore((state) => state.select);
  const { change, remove } = useSceneEditor();
  const [guides, setGuides] = useState<Guides>(NO_GUIDES);
  const { begin, follow, end } = useFrameDrag(setGuides);

  const visible = (scene?.items ?? [])
    .filter((item) => !item.isHidden)
    .map((item) => ({ item, box: boxOf(item, parts.find((part) => part.id === item.id)) }));
  const selected = visible.find(({ item }) => item.id === selectedId);
  const othersOf = (item: SceneItem) => visible.filter((other) => other.item.id !== item.id).map(({ box }) => box);

  const press = (event: PointerEvent<HTMLElement>, item: SceneItem, box: Place) => {
    select(item.id);
    onSelect();
    begin(event, item, box, othersOf(item), null);
  };
  const handleKey = (event: KeyboardEvent, item: SceneItem, box: Place) => {
    const step = ARROWS[event.key];
    if (event.key === "Escape") select(null);
    else if (item.isLocked) return;
    else if (event.key === "Delete" || event.key === "Backspace") remove(item.id);
    else if (step) {
      const by = event.shiftKey ? LARGE_STEP : 1;
      const next = movePlace(box, step[0] * PIXEL.x * by, step[1] * PIXEL.y * by);
      change(item.id, placeItem(item, box, next), `nudge ${item.id}`);
    } else return;
    event.preventDefault();
  };
  const dragHandlers = { onPointerMove: follow, onPointerUp: end, onPointerCancel: end };

  return (
    <div className={styles.stage} onPointerDown={() => select(null)}>
      {visible.map(({ item, box }) => {
        const classNames = [
          styles.frame,
          item.isLocked && styles.locked,
          item.id === selectedId && styles.selected,
          showsOutlines && isWidget(item.content) && styles.outlined,
        ];
        return (
          <div
            key={item.id}
            className={classNames.filter(Boolean).join(" ")}
            style={toVariables(box)}
            tabIndex={0}
            role="group"
            aria-label={t("sources.frameLabel", { name: nameOf(item) })}
            data-item={item.content.kind}
            onFocus={() => select(item.id)}
            onKeyDown={(event) => handleKey(event, item, box)}
            onPointerDown={(event) => press(event, item, box)}
            {...dragHandlers}
          >
            <span className={styles.label}>{nameOf(item)}</span>
          </div>
        );
      })}
      {selected && !selected.item.isLocked && (
        <div className={styles.handles} style={toVariables(selected.box)}>
          {CORNERS.map((corner) => (
            <span
              key={corner}
              className={`${styles.corner} ${styles[corner]}`}
              data-corner={corner}
              onPointerDown={(event) =>
                begin(event, selected.item, selected.box, othersOf(selected.item), corner)
              }
              {...dragHandlers}
            />
          ))}
        </div>
      )}
      {guides.x !== null && <span className={`${styles.guide} ${styles.vertical}`} style={toGuide(guides.x)} />}
      {guides.y !== null && <span className={`${styles.guide} ${styles.horizontal}`} style={toGuide(guides.y)} />}
    </div>
  );
}
