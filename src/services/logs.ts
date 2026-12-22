import { invoke } from "@tauri-apps/api/core";

type LogLevel = "info" | "warn" | "error";

export function writeLog(level: LogLevel, scope: string, message: string): void {
  void invoke("log_write", { level, scope, message }).catch(() => undefined);
}

export const exportLogs = (path: string) => invoke<void>("logs_export", { path });
