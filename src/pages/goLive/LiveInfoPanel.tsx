import { useTranslation } from "react-i18next";
import { ConfirmButton } from "../../components/ConfirmButton";
import { Panel } from "../../components/Panel";
import { ToggleRow } from "../../components/SettingRow";
import { TextField } from "../../components/TextField";
import type { GoLiveForm } from "../../hooks/useGoLiveForm";
import { useSessionStore } from "../../stores/sessionStore";
import { AreaPicker } from "./AreaPicker";
import { CoverField } from "./CoverField";
import { QualityFields } from "./QualityFields";
import styles from "./LiveInfoPanel.module.css";

function AccountRow() {
  const { t } = useTranslation("live");
  const uid = useSessionStore((state) => state.login.uid);
  const userName = useSessionStore((state) => state.room?.userName);
  const isLive = useSessionStore((state) => state.isLive);
  const signOut = useSessionStore((state) => state.signOut);
  const name = userName || t("account.fallbackName");
  return (
    <div className={styles.account}>
      <span className={styles.avatar} aria-hidden="true">
        {name.slice(0, 1)}
      </span>
      <span className={styles.accountText}>
        <strong>{name}</strong>
        <span className={styles.sub}>{uid ? t("account.subWithUid", { uid }) : t("account.sub")}</span>
      </span>
      <ConfirmButton
        label={t("account.signOut")}
        question={t("account.signOutQuestion")}
        confirmLabel={t("account.signOut")}
        disabled={isLive}
        onConfirm={() => void signOut().catch(() => undefined)}
      />
    </div>
  );
}

interface LiveInfoPanelProps {
  form: GoLiveForm;
  /** False where only the title can be changed and the stream ended. */
  canBroadcast: boolean;
}

/** Account, title, area, quality and what should happen right after going live. */
export function LiveInfoPanel({ form, canBroadcast }: LiveInfoPanelProps) {
  const { t } = useTranslation("live");
  const isLive = useSessionStore((state) => state.isLive);
  const areaGroups = useSessionStore((state) => state.areaGroups);
  const loadAreas = useSessionStore((state) => state.loadAreas);

  return (
    <Panel title={t("info.panel")}>
      <AccountRow />
      <TextField
        label={t("info.title")}
        placeholder={t("info.titlePlaceholder")}
        value={form.title}
        onChange={(event) => form.setTitle(event.target.value)}
      />
      <CoverField />
      {canBroadcast && (
        <>
          <AreaPicker
            value={form.area}
            groups={areaGroups}
            recents={form.recentAreas}
            isDisabled={isLive}
            onChoose={form.chooseArea}
            onRetry={() => void loadAreas()}
          />
          <QualityFields isDisabled={isLive} />
          <ToggleRow
            title={t("info.connectChat")}
            sub={t("info.connectChatSub")}
            isOn={form.connectChat}
            onToggle={form.setConnectChat}
          />
          <ToggleRow
            title={t("info.openOverlay")}
            sub={t("info.openOverlaySub")}
            isOn={form.openOverlay}
            onToggle={form.setOpenOverlay}
          />
          <ToggleRow
            title={t("info.startVoice")}
            sub={t("info.startVoiceSub")}
            isOn={form.startVoice}
            onToggle={form.setStartVoice}
          />
          <p className={styles.sub}>{t("reminder")}</p>
        </>
      )}
    </Panel>
  );
}
