import type { SpeakHandle } from "../engine/voiceEngine";

export const NO_SYSTEM_VOICE = "noSystemVoice";

export interface SystemSpeakRequest {
  text: string;
  /** `voiceURI` of the chosen voice; empty for the system default. */
  voice: string;
  speed: number;
  /** 0–100 */
  volume: number;
  language: string;
  startPaused: boolean;
  /** Reported with the outcome; used when this is a fallback for a failed provider. */
  errorCode?: string;
}

const MIN_RATE = 0.5;
const MAX_RATE = 2;

export function getSynthesis(): SpeechSynthesis | null {
  return typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null;
}

export function speakWithSystemVoice(request: SystemSpeakRequest): SpeakHandle {
  const synthesis = getSynthesis();
  if (!synthesis) {
    const noop = () => undefined;
    return { done: Promise.resolve({ errorCode: NO_SYSTEM_VOICE }), cancel: noop, pause: noop, resume: noop };
  }

  const utterance = new SpeechSynthesisUtterance(request.text);
  const voice = synthesis.getVoices().find((candidate) => candidate.voiceURI === request.voice);
  if (voice) utterance.voice = voice;
  utterance.lang = voice?.lang ?? request.language;
  utterance.rate = Math.min(MAX_RATE, Math.max(MIN_RATE, request.speed));
  utterance.volume = request.volume / 100;

  let hasStarted = false;
  let settle: () => void = () => undefined;
  const done = new Promise<{ errorCode?: string }>((resolve) => {
    settle = () => resolve(request.errorCode ? { errorCode: request.errorCode } : {});
  });
  utterance.onend = settle;
  utterance.onerror = settle;

  const start = () => {
    hasStarted = true;
    synthesis.speak(utterance);
  };
  if (!request.startPaused) start();

  return {
    done,
    cancel() {
      synthesis.cancel();
      settle();
    },
    pause() {
      if (hasStarted) synthesis.pause();
    },
    resume() {
      if (hasStarted) synthesis.resume();
      else start();
    },
  };
}
