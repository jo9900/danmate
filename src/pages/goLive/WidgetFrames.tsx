import { useRef, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { useLayout } from "../../hooks/useBroadcastChoices";
import type { WidgetPlace } from "../../services/broadcast";
import { movePlace, resizePlace, WIDGET_IDS, type WidgetId } from "../../utils/broadcast";
import styles from "./WidgetFrames.module.css";

const KEY_STEP = 0.01;
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-KEY_STEP, 0],
  ArrowRight: [KEY_STEP, 0],
  ArrowUp: [0, -KEY_STEP],
  ArrowDown: [0, KEY_STEP],
};

// Places are continuous values, so they reach the stylesheet as custom properties.
interface PlaceVariables extends CSSProperties {
  "--x": number;
  "--y": number;
  "--width": number;
  "--height": number;
}

type Edit = (place: WidgetPlace, dx: number, dy: number) => WidgetPlace;

interface WidgetFrameProps {
  id: WidgetId;
  place: WidgetPlace;
  onChange: (place: WidgetPlace) => void;
}

function WidgetFrame({ id, place, onChange }: WidgetFrameProps) {
  const { t } = useTranslation("broadcast");
  const dragRef = useRef<{ x: number; y: number; from: WidgetPlace; edit: Edit } | null>(null);
  const variables: PlaceVariables = {
    "--x": place.x,
    "--y": place.y,
    "--width": place.width,
    "--height": place.height,
  };

  const begin = (edit: Edit) => (event: PointerEvent<HTMLElement>) => {
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = { x: event.clientX, y: event.clientY, from: place, edit };
  };
  const drag = (event: PointerEvent<HTMLElement>) => {
    const start = dragRef.current;
    const picture = event.currentTarget.closest("[data-picture]")?.getBoundingClientRect();
    if (!start || !picture) return;
    const dx = (event.clientX - start.x) / picture.width;
    const dy = (event.clientY - start.y) / picture.height;
    onChange(start.edit(start.from, dx, dy));
  };
  const end = () => {
    dragRef.current = null;
  };
  const nudge = (event: KeyboardEvent) => {
    const step = ARROWS[event.key];
    if (!step) return;
    event.preventDefault();
    onChange((event.shiftKey ? resizePlace : movePlace)(place, ...step));
  };

  return (
    <div
      className={styles.frame}
      style={variables}
      tabIndex={0}
      role="group"
      aria-label={t("widgets.frameLabel", { name: t(`widgets.${id}.title`) })}
      onKeyDown={nudge}
      onPointerDown={begin(movePlace)}
      onPointerMove={drag}
      onPointerUp={end}
      onPointerCancel={end}
    >
      <span className={styles.label}>{t(`widgets.${id}.title`)}</span>
      <span
        className={styles.corner}
        onPointerDown={begin(resizePlace)}
        onPointerMove={drag}
        onPointerUp={end}
        onPointerCancel={end}
      />
    </div>
  );
}

/** Frames over the preview: drag one to move its widget, drag the corner to resize it. */
export function WidgetFrames() {
  const [layout, setLayout] = useLayout();
  return WIDGET_IDS.filter((id) => layout[id].isOn).map((id) => (
    <WidgetFrame key={id} id={id} place={layout[id]} onChange={(place) => setLayout({ ...layout, [id]: place })} />
  ));
}
