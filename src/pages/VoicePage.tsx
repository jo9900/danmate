import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";
import { ProviderForm } from "../features/voice/components/ProviderForm";
import { ProviderList } from "../features/voice/components/ProviderList";
import { RulesPanel } from "../features/voice/components/RulesPanel";
import { VoiceStatus } from "../features/voice/components/VoiceStatus";
import { useProviderEditor } from "../features/voice/hooks/useProviderEditor";
import { useVoiceStore } from "../features/voice/store";

function VoiceEditor() {
  const { t } = useTranslation("voice");
  const editor = useProviderEditor();

  const actions = (
    <>
      <Button disabled={editor.isBusy} onClick={() => void editor.preview()}>
        {t("actions.preview")}
      </Button>
      <Button variant="primary" disabled={editor.isBusy} onClick={() => void editor.save()}>
        {t("actions.saveAndUse")}
      </Button>
    </>
  );

  return (
    <PageFrame title={t("page.title")} hint={t("page.hint")} status={<VoiceStatus />} actions={actions}>
      <div className={layout.side}>
        <ProviderList selected={editor.selected} onSelect={editor.select} />
      </div>
      <ProviderForm editor={editor} />
      <div className={layout.side}>
        <RulesPanel />
      </div>
    </PageFrame>
  );
}

export function VoicePage() {
  const { t } = useTranslation("voice");
  const isLoaded = useVoiceStore((state) => state.isLoaded);

  useEffect(() => {
    void useVoiceStore.getState().load();
  }, []);

  if (!isLoaded) {
    return (
      <PageFrame title={t("page.title")} hint={t("page.hint")}>
        <Panel title={t("providers.title")} emptyText={t("page.loading")} />
      </PageFrame>
    );
  }
  return <VoiceEditor />;
}
