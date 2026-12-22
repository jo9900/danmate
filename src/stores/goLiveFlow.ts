import dayjs from "dayjs";
import {
  connectDanmaku,
  disconnectDanmaku,
  startLive,
  stopLive,
  toCommandError,
  type CommandError,
} from "../services/bilibili";
import { pushObsStream, stopObsStream } from "../services/obs";
import type { AreaChoice } from "../utils/areas";
import { useLiveStore } from "./liveStore";
import { useOverlayStore } from "./overlayStore";
import { useSessionStore } from "./sessionStore";

export interface StartLiveOptions {
  area: AreaChoice;
  title: string;
  connectChat: boolean;
  openOverlay: boolean;
  /** Push the address and key into OBS and start its stream. */
  pushToObs: boolean;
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

/** Goes live, then runs the optional follow-up steps. Resolves to whether the stream started. */
export async function runStartLive(options: StartLiveOptions): Promise<boolean> {
  const session = useSessionStore.getState();
  session.setFlowResult(null, []);
  let stream;
  try {
    stream = await startLive(options.area.id, options.title);
  } catch (reason) {
    return failFlow(reason);
  }
  useLiveStore.getState().resetSession();
  session.setLive(stream, dayjs().valueOf());

  const warnings: CommandError[] = [];
  if (stream.titleError) warnings.push(stream.titleError);
  if (options.pushToObs) {
    const isPushed = await attempt(warnings, () => pushObsStream(stream.server, stream.key, true));
    useSessionStore.setState({ obsStartedByUs: isPushed });
    void session.refreshObs();
  }
  if (options.connectChat) await attempt(warnings, connectDanmaku);
  if (options.openOverlay) {
    const overlay = useOverlayStore.getState();
    const wasVisible = overlay.status.visible;
    const isShown = await attempt(warnings, () => overlay.setVisible(true));
    useSessionStore.setState({ overlayOpenedByUs: isShown && !wasVisible });
  }
  session.setFlowResult(null, warnings);
  void session.refreshRoom();
  return true;
}

/** Ends the stream, then undoes what the start flow set up. Resolves to whether the stream ended. */
export async function runStopLive(): Promise<boolean> {
  const session = useSessionStore.getState();
  session.setFlowResult(null, []);
  try {
    await stopLive();
  } catch (reason) {
    return failFlow(reason);
  }
  const { obsStartedByUs, overlayOpenedByUs } = session;
  session.setOffline();

  const warnings: CommandError[] = [];
  if (obsStartedByUs) await attempt(warnings, stopObsStream);
  await attempt(warnings, disconnectDanmaku);
  if (overlayOpenedByUs) await attempt(warnings, () => useOverlayStore.getState().setVisible(false));
  session.setFlowResult(null, warnings);
  void session.refreshObs();
  void session.refreshRoom();
  return true;
}
