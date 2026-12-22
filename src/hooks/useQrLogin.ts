import { useCallback, useEffect, useRef, useState } from "react";
import QRCode from "qrcode";
import { pollQrLogin, startQrLogin, type QrPollState } from "../services/login";

const POLL_INTERVAL_MS = 2000;
const QR_IMAGE_SIZE = 440;

export type QrLoginPhase = "loading" | QrPollState | "error";

interface UseQrLoginResult {
  phase: QrLoginPhase;
  qrImage: string | null;
  restart: () => void;
}

export function useQrLogin(enabled: boolean, onDone: () => void): UseQrLoginResult {
  const [phase, setPhase] = useState<QrLoginPhase>("loading");
  const [qrImage, setQrImage] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const onDoneRef = useRef(onDone);
  onDoneRef.current = onDone;

  const restart = useCallback(() => setAttempt((value) => value + 1), []);

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    let timer: number | undefined;

    const poll = async (qrcodeKey: string) => {
      try {
        const state = await pollQrLogin(qrcodeKey);
        if (cancelled) return;
        setPhase(state);
        if (state === "done") return onDoneRef.current();
        if (state === "expired") return;
        timer = window.setTimeout(() => void poll(qrcodeKey), POLL_INTERVAL_MS);
      } catch {
        if (!cancelled) setPhase("error");
      }
    };

    const begin = async () => {
      setPhase("loading");
      setQrImage(null);
      try {
        const qrCode = await startQrLogin();
        const image = await QRCode.toDataURL(qrCode.url, { margin: 1, width: QR_IMAGE_SIZE });
        if (cancelled) return;
        setQrImage(image);
        setPhase("waiting");
        timer = window.setTimeout(() => void poll(qrCode.qrcodeKey), POLL_INTERVAL_MS);
      } catch {
        if (!cancelled) setPhase("error");
      }
    };

    void begin();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [enabled, attempt]);

  return { phase, qrImage, restart };
}
