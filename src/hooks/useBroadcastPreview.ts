import { useEffect, useRef, useState, type RefObject } from "react";
import {
  closeBroadcast,
  openBroadcast,
  setBroadcastSounds,
  setPreviewSize,
  showBroadcastScene,
} from "../services/broadcast";
import { useSceneStore } from "../stores/sceneStore";
import { currentScene, toSceneChoice } from "../utils/scenes";
import { useFade, useSounds } from "./useBroadcastChoices";

const FADE_MS = 300;
const HEAD_BYTES = 8;
/** Resizing the window changes the size many times a second. */
const SIZE_SETTLED_MS = 150;
const COLORS: VideoColorSpaceInit = {
  primaries: "bt709",
  transfer: "iec61966-2-1",
  matrix: "bt709",
  fullRange: false,
};

const ignoreFailure = () => undefined;

function paint(canvas: HTMLCanvasElement, picture: ArrayBuffer): void {
  const [width, height] = new Uint32Array(picture, 0, 2);
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
  const frame = new VideoFrame(new Uint8Array(picture, HEAD_BYTES), {
    format: "NV12",
    codedWidth: width,
    codedHeight: height,
    timestamp: 0,
    colorSpace: COLORS,
  });
  canvas.getContext("2d", { alpha: false })?.drawImage(frame, 0, 0);
  frame.close();
}

/** Asks for exactly the pixels the preview takes up on the screen. */
function usePreviewSize(canvasRef: RefObject<HTMLCanvasElement | null>, isOpen: boolean): void {
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!isOpen || !canvas) return;
    let timer: number | undefined;
    const send = () => {
      const { width, height } = canvas.getBoundingClientRect();
      const scale = window.devicePixelRatio;
      void setPreviewSize(Math.round(width * scale), Math.round(height * scale)).catch(ignoreFailure);
    };
    send();
    const observer = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(send, SIZE_SETTLED_MS);
    });
    observer.observe(canvas);
    return () => {
      observer.disconnect();
      window.clearTimeout(timer);
    };
  }, [canvasRef, isOpen]);
}

/** Captures while the page is open, keeps the backend in step with the choices, and paints the preview. */
export function useBroadcastPreview(): RefObject<HTMLCanvasElement | null> {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [isOpen, setIsOpen] = useState(false);
  const { sounds, isLoaded: areSoundsLoaded } = useSounds();
  const [hasFade, , isFadeLoaded] = useFade();
  const scene = useSceneStore(({ book }) => (book ? currentScene(book) : null));
  const handles = useSceneStore((state) => state.handles);
  usePreviewSize(canvasRef, isOpen);

  useEffect(() => {
    let isGone = false;
    openBroadcast((picture) => canvasRef.current && paint(canvasRef.current, picture))
      .then(() => !isGone && setIsOpen(true))
      .catch(ignoreFailure);
    return () => {
      isGone = true;
      void closeBroadcast().catch(ignoreFailure);
    };
  }, []);

  useEffect(() => {
    if (!isOpen || !scene || !isFadeLoaded) return;
    void showBroadcastScene(toSceneChoice(scene, handles), hasFade ? FADE_MS : 0).catch(ignoreFailure);
  }, [isOpen, scene, handles, hasFade, isFadeLoaded]);

  useEffect(() => {
    if (!isOpen || !areSoundsLoaded) return;
    const choices = sounds.map(({ id, input, volume, isMuted }) => ({ id, input, volume, isMuted }));
    void setBroadcastSounds(choices).catch(ignoreFailure);
  }, [isOpen, areSoundsLoaded, sounds]);

  return canvasRef;
}
