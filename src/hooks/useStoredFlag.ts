import { useCallback, useState } from "react";

export function useStoredFlag(key: string): [boolean, (value: boolean) => void] {
  const [flag, setFlag] = useState(() => localStorage.getItem(key) === "1");

  const update = useCallback(
    (value: boolean) => {
      if (value) localStorage.setItem(key, "1");
      else localStorage.removeItem(key);
      setFlag(value);
    },
    [key],
  );

  return [flag, update];
}
