import { useCallback } from "react";
import dayjs from "dayjs";
import { pickSavePath } from "../services/dialogs";
import { exportLogs } from "../services/logs";
import { useTransientValue } from "./useTransientValue";

const OUTCOME_MS = 3000;

export type LogExportOutcome = "exported" | "exportFailed";

interface UseLogExportResult {
  outcome: LogExportOutcome | null;
  exportToFile: () => void;
}

/** Asks where to save, then writes the log file there. */
export function useLogExport(): UseLogExportResult {
  const [outcome, showOutcome] = useTransientValue<LogExportOutcome>(OUTCOME_MS);

  const exportToFile = useCallback(() => {
    const run = async () => {
      const path = await pickSavePath(`streamerpal-${dayjs().format("YYYYMMDD-HHmm")}.log`);
      if (path === null) return;
      await exportLogs(path);
      showOutcome("exported");
    };
    run().catch(() => showOutcome("exportFailed"));
  }, [showOutcome]);

  return { outcome, exportToFile };
}
