import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { emitTestEvent } from "../services/liveEvents";

interface UseTestAlertResult {
  hasFailed: boolean;
  send: () => void;
}

/** Publishes a made-up viewer entering, gift, chat line and super chat through the real event pipeline. */
export function useTestAlert(): UseTestAlertResult {
  const { t } = useTranslation("overlay");
  const [hasFailed, setHasFailed] = useState(false);

  const send = useCallback(() => {
    const sender = { user: t("sample.testUser"), uid: 0 };
    const run = async () => {
      await emitTestEvent({ ...sender, kind: "enter" });
      await emitTestEvent({ ...sender, kind: "gift", giftName: t("sample.giftName"), count: 1, priceCny: 0 });
      await emitTestEvent({ ...sender, kind: "chat", text: t("sample.testChat") });
      await emitTestEvent({ ...sender, kind: "superChat", text: t("sample.testSuperChat"), priceCny: 30 });
    };
    run()
      .then(() => setHasFailed(false))
      .catch(() => setHasFailed(true));
  }, [t]);

  return { hasFailed, send };
}
