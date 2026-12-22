import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { CopyButton } from "../components/CopyButton";
import { PageFrame } from "../components/PageFrame";
import { StatusFacts, type StatusFact } from "../components/StatusFacts";
import { useTestAlert } from "../hooks/useTestAlert";
import { useWidgetPrefs } from "../hooks/useWidgetPrefs";
import { useWidgetsInfo } from "../hooks/useWidgetsInfo";
import { useOverlayStore } from "../stores/overlayStore";
import layout from "../components/Layout.module.css";
import { OverlayPreview } from "./overlay/OverlayPreview";
import { StylePanel } from "./overlay/StylePanel";
import { WidgetsPanel } from "./overlay/WidgetsPanel";

export function OverlayPage() {
  const { t } = useTranslation("overlay");
  const widgetsInfo = useWidgetsInfo();
  const { prefs, change } = useWidgetPrefs();
  const status = useOverlayStore((state) => state.status);
  const refresh = useOverlayStore((state) => state.refresh);
  const toggleVisible = useOverlayStore((state) => state.toggleVisible);
  const toggleLocked = useOverlayStore((state) => state.toggleLocked);
  const testAlert = useTestAlert();

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const overlayState = !status.visible ? "hidden" : status.locked ? "locked" : "unlocked";
  const facts: StatusFact[] = [
    { label: t("facts.overlay"), value: t(`facts.${overlayState}`) },
    {
      label: t("facts.widgetAddress"),
      value: widgetsInfo ? t("facts.port", { port: widgetsInfo.port }) : t("facts.unavailable"),
    },
  ];
  if (testAlert.hasFailed) facts.push({ label: t("actions.test"), value: t("actions.testFailed") });

  const actions = (
    <>
      <CopyButton text={widgetsInfo?.urls.all ?? null} label={t("actions.copyAll")} />
      <Button onClick={testAlert.send}>{t("actions.test")}</Button>
      <Button aria-pressed={status.visible} onClick={toggleVisible}>
        {t(status.visible ? "actions.hide" : "actions.show")}
      </Button>
      <Button variant="primary" onClick={toggleLocked}>
        {t(status.locked ? "actions.unlock" : "actions.lock")}
      </Button>
    </>
  );

  return (
    <PageFrame title={t("title")} hint={t("hint")} status={<StatusFacts facts={facts} />} actions={actions}>
      <OverlayPreview prefs={prefs} />
      <div className={layout.side}>
        <WidgetsPanel prefs={prefs} urls={widgetsInfo?.urls ?? null} onChange={change} />
        <StylePanel prefs={prefs} isLocked={status.locked} onChange={change} onToggleLock={toggleLocked} />
      </div>
    </PageFrame>
  );
}
