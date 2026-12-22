import { useEffect, useRef, useState, type RefObject } from "react";

interface UseAutoScrollResult<T extends HTMLElement> {
  listRef: RefObject<T | null>;
  isPaused: boolean;
  pause: () => void;
  resume: () => void;
}

/** Keeps a list scrolled to its end whenever `contentKey` changes, except while paused. */
export function useAutoScroll<T extends HTMLElement>(contentKey: string | number): UseAutoScrollResult<T> {
  const listRef = useRef<T>(null);
  const [isPaused, setIsPaused] = useState(false);

  useEffect(() => {
    const list = listRef.current;
    if (!list || isPaused) return;
    list.scrollTop = list.scrollHeight;
  }, [contentKey, isPaused]);

  return { listRef, isPaused, pause: () => setIsPaused(true), resume: () => setIsPaused(false) };
}
