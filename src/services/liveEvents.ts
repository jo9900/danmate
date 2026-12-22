import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { LiveEvent, LiveEventInput } from "../types/liveEvent";

export type { UnlistenFn };

const LIVE_EVENT_NAME = "live-event";

export function subscribeLiveEvents(handler: (event: LiveEvent) => void): Promise<UnlistenFn> {
  return listen<LiveEvent>(LIVE_EVENT_NAME, (message) => handler(message.payload));
}

/** Publishes a made-up event through the real pipeline, for the test buttons. */
export const emitTestEvent = (event: LiveEventInput) => invoke<void>("debug_emit_event", { event });
