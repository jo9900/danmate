import { useEffect, useRef, useState, type RefObject } from "react";
import {
  closeBroadcast,
  openBroadcast,
  PREVIEW_HEIGHT,
  PREVIEW_WIDTH,
  setBroadcastLayout,
  setBroadcastPicture,
  setBroadcastSounds,
} from "../services/broadcast";
import { useBroadcastStore } from "../stores/broadcastStore";
import { useLayout, usePicture, useSounds } from "./useBroadcastChoices";

const ignoreFailure = () => undefined;

/** Captures while the page is open, keeps the backend in step with the choices, and paints the preview. */
export function useBroadcastPreview(): RefObject<HTMLCanvasElement | null> {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [isOpen, setIsOpen] = useState(false);
  const [picture, , isPictureLoaded] = usePicture();
  const { sounds, isLoaded: areSoundsLoaded } = useSounds();
  const [layout, , isLayoutLoaded] = useLayout();
  const pickedHandle = useBroadcastStore((state) => state.pickedHandle);

  useEffect(() => {
    let isGone = false;
    const paint = (pixels: ArrayBuffer) => {
      const image = new ImageData(new Uint8ClampedArray(pixels), PREVIEW_WIDTH, PREVIEW_HEIGHT);
      canvasRef.current?.getContext("2d")?.putImageData(image, 0, 0);
    };
    openBroadcast(paint)
      .then(() => !isGone && setIsOpen(true))
      .catch(ignoreFailure);
    return () => {
      isGone = true;
      void closeBroadcast().catch(ignoreFailure);
    };
  }, []);

  useEffect(() => {
    if (!isOpen || !isPictureLoaded) return;
    const choice = picture?.kind === "window" ? { ...picture, handle: pickedHandle } : picture;
    void setBroadcastPicture(choice).catch(ignoreFailure);
  }, [isOpen, isPictureLoaded, picture, pickedHandle]);

  useEffect(() => {
    if (!isOpen || !areSoundsLoaded) return;
    const choices = sounds.map(({ id, input, volume, isMuted }) => ({ id, input, volume, isMuted }));
    void setBroadcastSounds(choices).catch(ignoreFailure);
  }, [isOpen, areSoundsLoaded, sounds]);

  useEffect(() => {
    if (isOpen && isLayoutLoaded) void setBroadcastLayout(layout).catch(ignoreFailure);
  }, [isOpen, isLayoutLoaded, layout]);

  return canvasRef;
}
