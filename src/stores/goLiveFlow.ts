import dayjs from "dayjs";
import {
  connectDanmaku,
  disconnectDanmaku,
  startLive,
  stopLive,
  toCommandError,
  type CommandError,
} from "../services/bilibili";
import { connectBroadcast, prepareBroadcast, stopBroadcast, type BroadcastFormat } from "../services/broadcast";
import type { AreaChoice } from "../utils/areas";
import { useLiveStore } from "./liveStore";
import { useOverlayStore } from "./overlayStore";
import { useSessionStore } from "./sessionStore";

export interface StartLiveOptions {
  area: AreaChoice;
  title: string;
  connectChat: boolean;
  openOverlay: boolean;
  format: BroadcastFormat;
}

/** Runs a follow-up step; a failure is collected instead of stopping the flow. */
async function attempt(warnings: CommandError[], step: () => Promise<void>): Promise<boolean> {
  try {
    await step();
    return true;
  } catch (reason) {
    warnings.push(toCommandError(reason));
    return false;
  }
}

function failFlow(reason: unknown): boolean {
  const error = toCommandError(reason);
  const session = useSessionStore.getState();
  session.setFlowResult(error, []);
  if (error.code === "loginExpired") session.markLoginExpired();
  return false;
}

/**
 * Gets the encoder ready, goes live and starts sending, then runs the optional
 * follow-up steps. A stream that is already live is picked up again.
 * Resolves to whether the stream started.
 */
export async function runStartLive(options: StartLiveOptions): Promise<boolean> {
  const session = useSessionStore.getState();
  session.setFlowResult(null, []);
  let stream;
  try {
    await prepareBroadcast(options.format);
    stream = await startLive(options.area.id, options.title);
    await connectBroadcast(stream.server, stream.key);
  } catch (reason) {
    await stopBroadcast().catch(() => undefined);
    return failFlow(reason);
  }
  if (!session.isLive) useLiveStore.getState().resetSession();
  session.setLive(session.liveStartedAtMs ?? dayjs().valueOf());

  const warnings: CommandError[] = [];
  if (stream.titleError) warnings.push(stream.titleError);
  if (options.connectChat) await attempt(warnings, connectDanmaku);
  if (options.openOverlay) {
    const overlay = useOverlayStore.getState();
    const wasVisible = overlay.status.visible;
    const isShown = await attempt(warnings, () => overlay.setVisible(true));
    if (!wasVisible) useSessionStore.setState({ overlayOpenedByUs: isShown });
  }
  session.setFlowResult(null, warnings);
  void session.refreshRoom();
  return true;
}

/**
 * Stops sending at once, ends the stream, then undoes what the start flow set up.
 * Resolves to whether the stream ended.
 */
export async function runStopLive(): Promise<boolean> {
  const session = useSessionStore.getState();
  session.setFlowResult(null, []);
  await stopBroadcast().catch(() => undefined);
  try {
    await stopLive();
  } catch (reason) {
    return failFlow(reason);
  }
  const { overlayOpenedByUs } = session;
  session.setOffline();

  const warnings: CommandError[] = [];
  await attempt(warnings, disconnectDanmaku);
  if (overlayOpenedByUs) await attempt(warnings, () => useOverlayStore.getState().setVisible(false));
  session.setFlowResult(null, warnings);
  void session.refreshRoom();
  return true;
}
