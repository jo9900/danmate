import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { cropRect, panCrop, type Crop } from "../../utils/coverCrop";
import styles from "./CoverCropper.module.css";

const KEY_STEP = 0.02;
const KEY_MOVES: Record<string, [number, number]> = {
  ArrowLeft: [-KEY_STEP, 0],
  ArrowRight: [KEY_STEP, 0],
  ArrowUp: [0, -KEY_STEP],
  ArrowDown: [0, KEY_STEP],
};

interface CoverCropperProps {
  picture: HTMLImageElement;
  crop: Crop;
  isDisabled: boolean;
  onChange: (crop: Crop) => void;
}

const percent = (share: number) => `${share * 100}%`;

/** The 4:3 frame of the cover with the picture behind it, moved by dragging or the arrow keys. */
export function CoverCropper({ picture, crop, isDisabled, onChange }: CoverCropperProps) {
  const { t } = useTranslation("live");
  const dragRef = useRef<{ x: number; y: number; crop: Crop } | null>(null);
  const size = { width: picture.naturalWidth, height: picture.naturalHeight };
  const part = cropRect(size, crop);

  const begin = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || isDisabled) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = { x: event.clientX, y: event.clientY, crop };
  };

  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag || isDisabled) return;
    const frame = event.currentTarget.getBoundingClientRect();
    const [byX, byY] = [(event.clientX - drag.x) / frame.width, (event.clientY - drag.y) / frame.height];
    onChange(panCrop(size, drag.crop, byX, byY));
  };

  const end = () => {
    dragRef.current = null;
  };

  const nudge = (event: KeyboardEvent) => {
    const move = KEY_MOVES[event.key];
    if (!move || isDisabled) return;
    event.preventDefault();
    onChange(panCrop(size, crop, ...move));
  };

  return (
    <div
      className={styles.frame}
      role="group"
      aria-label={t("cover.cropLabel")}
      tabIndex={0}
      onPointerDown={begin}
      onPointerMove={follow}
      onPointerUp={end}
      onPointerCancel={end}
      onKeyDown={nudge}
    >
      <img
        src={picture.src}
        alt=""
        draggable={false}
        className={styles.picture}
        style={{
          width: percent(size.width / part.width),
          height: percent(size.height / part.height),
          left: percent(-part.x / part.width),
          top: percent(-part.y / part.height),
        }}
      />
      <span className={styles.wideArea} aria-hidden="true" />
    </div>
  );
}
