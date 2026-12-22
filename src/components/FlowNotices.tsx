import { useTranslation } from "react-i18next";
import { useSessionStore } from "../stores/sessionStore";
import { ErrorNotice } from "./ErrorNotice";

const CODES_WITH_OWN_SCREEN = ["needFaceAuth", "loginExpired"];

/** What went wrong in the last start or stop, if anything. */
export function FlowNotices() {
  const { t } = useTranslation();
  const flowError = useSessionStore((state) => state.flowError);
  const flowWarnings = useSessionStore((state) => state.flowWarnings);
  const showsError = flowError && !CODES_WITH_OWN_SCREEN.includes(flowError.code);
  return (
    <>
      {showsError && <ErrorNotice error={flowError} context={t("flow.failed")} />}
      {flowWarnings.map((warning, index) => (
        <ErrorNotice key={`${warning.code}-${index}`} error={warning} context={t("flow.partlyFailed")} />
      ))}
    </>
  );
}
