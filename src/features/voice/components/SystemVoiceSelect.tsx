import { useTranslation } from "react-i18next";
import { useSystemVoices } from "../hooks/useSystemVoices";
import controls from "./controls.module.css";

interface SystemVoiceSelectProps {
  value: string;
  onChange: (voiceUri: string) => void;
}

export function SystemVoiceSelect({ value, onChange }: SystemVoiceSelectProps) {
  const { t } = useTranslation("voice");
  const voices = useSystemVoices();

  return (
    <label className={controls.field}>
      <span className={controls.label}>{t("form.systemVoice")}</span>
      <select className={controls.input} value={value} onChange={(event) => onChange(event.target.value)}>
        <option value="">{t("form.systemVoiceDefault")}</option>
        {voices.map((voice) => (
          <option key={voice.voiceURI} value={voice.voiceURI}>
            {`${voice.name} (${voice.lang})`}
          </option>
        ))}
      </select>
      {voices.length === 0 && <span className={controls.hint}>{t("form.systemVoiceMissing")}</span>}
    </label>
  );
}
