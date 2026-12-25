import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import { Panel } from "../../../components/Panel";
import { SegmentedControl } from "../../../components/SegmentedControl";
import { openExternal } from "../../../services/links";
import type { MinimaxSite } from "../../../services/tts";
import type { ProviderEditor } from "../hooks/useProviderEditor";
import { PROVIDER_FIELDS, SPEED_RANGES } from "../providerFields";
import { useVoiceStore } from "../store";
import { MELOTTS_PROVIDER, SYSTEM_PROVIDER, isKeyedProvider } from "../types";
import { ApiKeyField } from "./ApiKeyField";
import { MelottsPanel } from "./MelottsPanel";
import { MinimaxTuning } from "./MinimaxTuning";
import { RecentVoices } from "./RecentVoices";
import { SliderField } from "./SliderField";
import { SystemVoiceSelect } from "./SystemVoiceSelect";
import { TextField } from "./TextField";
import controls from "./controls.module.css";
import styles from "./ProviderForm.module.css";

const SPEED_STEP = 0.05;
/** Where MiniMax lists its voices and their ids; the two sites have separate libraries. */
const MINIMAX_VOICE_LIBRARY: Record<MinimaxSite, string> = {
  cn: "https://www.minimax.cn/audio/voices",
  intl: "https://www.minimax.io/audio/voices",
};

interface ProviderFormProps {
  editor: ProviderEditor;
}

export function ProviderForm({ editor }: ProviderFormProps) {
  const { t } = useTranslation("voice");
  const hasKey = useVoiceStore((state) => state.hasKey);
  const recentVoices = useVoiceStore((state) => state.settings.recentVoices);
  const forgetVoice = useVoiceStore((state) => state.forgetVoice);
  const noteVoice = useVoiceStore((state) => state.noteVoice);
  const { selected, draft, change } = editor;
  const providerName = t(`providers.${selected}.name`);
  const speedRange = SPEED_RANGES[selected];
  const siteOptions: { value: MinimaxSite; label: string }[] = [
    { value: "cn", label: t("form.siteCn") },
    { value: "intl", label: t("form.siteIntl") },
  ];

  return (
    <Panel title={providerName}>
      {selected === "minimax" && (
        <div className={controls.field}>
          <span className={controls.label}>{t("form.site")}</span>
          <div>
            <SegmentedControl
              label={t("form.site")}
              options={siteOptions}
              value={draft.site}
              onChange={(site) => change({ site })}
            />
          </div>
          <p className={controls.hint}>{t("form.siteHint")}</p>
        </div>
      )}
      {isKeyedProvider(selected) && (
        <>
          <ApiKeyField
            key={`${selected}-${editor.keyRevision}`}
            isSaved={hasKey[selected]}
            value={editor.keyInput}
            onChange={editor.setKeyInput}
            onRemove={() => void editor.removeKey()}
          />
          <div className={styles.grid}>
            {PROVIDER_FIELDS[selected].map((field) => (
              <TextField
                key={field.key}
                className={field.isHalfWidth ? undefined : styles.wide}
                label={t(`fields.${selected}.${field.key}.label`)}
                placeholder={t(`fields.${selected}.${field.key}.placeholder`)}
                value={draft[field.key]}
                required={field.isRequired}
                onChange={(value) => change({ [field.key]: value })}
              />
            ))}
          </div>
          {selected === "minimax" && (
            <div className={controls.field}>
              <div>
                <Button isSmall onClick={() => void openExternal(MINIMAX_VOICE_LIBRARY[draft.site]).catch(() => undefined)}>
                  {t("form.minimaxLibrary")}
                </Button>
              </div>
              <p className={controls.hint}>{t("form.minimaxLibraryHint")}</p>
            </div>
          )}
          <RecentVoices
            voices={recentVoices[selected]}
            current={draft.voice}
            onPick={(voice) => change({ voice })}
            onForget={(voice) => forgetVoice(selected, voice)}
            onNote={(voice, note) => noteVoice(selected, voice, note)}
          />
        </>
      )}
      {selected === "minimax" && <MinimaxTuning config={draft} onChange={change} />}
      {selected === MELOTTS_PROVIDER && <MelottsPanel />}
      {selected === SYSTEM_PROVIDER && (
        <SystemVoiceSelect value={draft.voice} onChange={(voice) => change({ voice })} />
      )}
      <SliderField
        label={t("form.speed")}
        value={Math.min(speedRange.max, Math.max(speedRange.min, draft.speed))}
        min={speedRange.min}
        max={speedRange.max}
        step={SPEED_STEP}
        valueText={t("form.speedValue", { value: draft.speed.toFixed(2) })}
        onChange={(speed) => change({ speed })}
      />
      <p className={controls.hint}>
        {isKeyedProvider(selected)
          ? `${t("form.keyNote", { provider: providerName })}${t("form.previewNote")}`
          : t(`form.${selected}Note`)}
      </p>
      {editor.notice && (
        <p className={editor.notice.tone === "error" ? styles.error : styles.ok} role="status">
          {editor.notice.text}
        </p>
      )}
    </Panel>
  );
}
