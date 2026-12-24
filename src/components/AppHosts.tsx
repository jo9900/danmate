import { useBroadcastWatch } from "../hooks/useBroadcastWatch";
import { useCloseGuard } from "../hooks/useCloseGuard";
import { useGlobalShortcuts } from "../hooks/useGlobalShortcuts";
import { useLiveEventsFeed } from "../hooks/useLiveEventsFeed";
import { useSessionBootstrap } from "../hooks/useSessionBootstrap";
import { useWidgetConfigSync } from "../hooks/useWidgetConfigSync";

/** Mounted once at the app root: runs the background work that outlives any single page. */
export function AppHosts(): null {
  useLiveEventsFeed();
  useSessionBootstrap();
  useBroadcastWatch();
  useWidgetConfigSync();
  useGlobalShortcuts();
  useCloseGuard();
  return null;
}
