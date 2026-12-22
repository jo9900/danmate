import dayjs from "dayjs";
import duration from "dayjs/plugin/duration";

dayjs.extend(duration);

export function formatCount(value: number): string {
  return Math.round(value)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** `01:12:47`; hours keep counting past 24. */
export function formatElapsed(elapsedMs: number): string {
  const elapsed = dayjs.duration(Math.max(0, elapsedMs));
  const hours = Math.floor(elapsed.asHours()).toString().padStart(2, "0");
  return `${hours}:${elapsed.format("mm:ss")}`;
}

export function formatClock(tsMs: number): string {
  return dayjs(tsMs).format("HH:mm");
}
