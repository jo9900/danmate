import { useEffect, useState } from "react";
import { getWidgetsInfo, type WidgetsInfo } from "../services/widgets";

/** Port and addresses of the local widget server; null until known or when it is not running. */
export function useWidgetsInfo(): WidgetsInfo | null {
  const [info, setInfo] = useState<WidgetsInfo | null>(null);

  useEffect(() => {
    let isCancelled = false;
    getWidgetsInfo()
      .then((loaded) => {
        if (!isCancelled) setInfo(loaded);
      })
      .catch(() => undefined);
    return () => {
      isCancelled = true;
    };
  }, []);

  return info;
}
