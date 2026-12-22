import { useCallback, useEffect, useState } from "react";

/** A show/hide flag for a secret that hides again as soon as the window loses focus. */
export function useAutoMask(): [boolean, () => void] {
  const [isRevealed, setIsRevealed] = useState(false);

  useEffect(() => {
    if (!isRevealed) return;
    const mask = () => setIsRevealed(false);
    const maskWhenHidden = () => {
      if (document.visibilityState === "hidden") mask();
    };
    window.addEventListener("blur", mask);
    document.addEventListener("visibilitychange", maskWhenHidden);
    return () => {
      window.removeEventListener("blur", mask);
      document.removeEventListener("visibilitychange", maskWhenHidden);
    };
  }, [isRevealed]);

  const toggle = useCallback(() => setIsRevealed((value) => !value), []);
  return [isRevealed, toggle];
}
