import { useEffect } from "react";
import { useSceneStore } from "../stores/sceneStore";

const TEXT_INPUTS = "input:not([type=range]):not([type=checkbox]):not([type=color]), textarea";

/** Ctrl+Z and Ctrl+Y for the scenes. Text fields keep their own undo. */
export function useUndoKeys(): void {
  useEffect(() => {
    const handle = (event: KeyboardEvent) => {
      if (!event.ctrlKey && !event.metaKey) return;
      if (event.target instanceof Element && event.target.matches(TEXT_INPUTS)) return;
      const key = event.key.toLowerCase();
      const isRedo = key === "y" || (key === "z" && event.shiftKey);
      if (!isRedo && key !== "z") return;
      event.preventDefault();
      const { undo, redo } = useSceneStore.getState();
      (isRedo ? redo : undo)();
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, []);
}
