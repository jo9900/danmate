import { useTranslation } from "react-i18next";
import { Button } from "../components/Button";
import { PageFrame } from "../components/PageFrame";
import { Panel } from "../components/Panel";
import layout from "../components/Layout.module.css";

export function OverlayPage() {
  const { t } = useTranslation();
  return (
    <PageFrame
      title={t("overlay.title")}
      hint={t("overlay.hint")}
      actions={
        <Button variant="primary" disabled>
          {t("overlay.lock")}
        </Button>
      }
    >
      <Panel title={t("overlay.preview")} emptyText={t("overlay.previewEmpty")} />
      <div className={layout.side}>
        <Panel title={t("overlay.widgets")} emptyText={t("overlay.widgetsEmpty")} />
      </div>
    </PageFrame>
  );
}
