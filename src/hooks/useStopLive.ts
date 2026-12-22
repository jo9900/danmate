import { useCallback, useState } from "react";
import { runStopLive } from "../stores/goLiveFlow";

interface UseStopLiveResult {
  isStopping: boolean;
  stop: () => void;
}

export function useStopLive(): UseStopLiveResult {
  const [isStopping, setIsStopping] = useState(false);
  const stop = useCallback(() => {
    setIsStopping(true);
    void runStopLive().finally(() => setIsStopping(false));
  }, []);
  return { isStopping, stop };
}
