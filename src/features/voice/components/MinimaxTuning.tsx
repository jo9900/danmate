import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../../components/Button";
import type { ProviderConfig } from "../types";
import {
  DEFAULT_TUNING,
  emotionsFor,
  MODIFY_RANGE,
  PITCH_RANGE,
  SOUND_EFFECTS,
  isTuned,
} from "../minimaxTuning";
import { PronunciationEditor } from "./PronunciationEditor";
import { SliderField } from "./SliderField";
import controls from "./controls.module.css";
import styles from "./MinimaxTuning.module.css";

interface ChoiceFieldProps {
  label: string;
  hint?: string;
  value: string;
  options: readonly { value: string; label: string }[];
  onChange: (value: string) => void;
}

function ChoiceField({ label, hint, value, options, onChange }: ChoiceFieldProps) {
  return (
    <label className={controls.field}>
      <span className={controls.label}>{label}</span>
      <select className={controls.input} value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      {hint && <span className={controls.hint}>{hint}</span>}
    </label>
  );
}

const signed = (value: number) => (value > 0 ? `+${value}` : String(value));

interface MinimaxTuningProps {
  config: ProviderConfig;
  onChange: (patch: Partial<ProviderConfig>) => void;
}

/** How the MiniMax voice sounds: emotion up front, finer colouring behind "more". */
export function MinimaxTuning({ config, onChange }: MinimaxTuningProps) {
  const { t } = useTranslation("voice");
  const hasFineTuning =
    config.pitch !== 0 ||
    config.modifyPitch !== 0 ||
    config.modifyIntensity !== 0 ||
    config.modifyTimbre !== 0 ||
    config.soundEffect !== "" ||
    config.pronunciations.length > 0;
  const [isOpen, setIsOpen] = useState(hasFineTuning);

  const emotions = emotionsFor(config.model);
  const emotionOptions = emotions.map((value) => ({ value, label: t(`tuning.emotions.${value || "auto"}`) }));
  const cheerOptions = emotions.map((value) => ({ value, label: t(`tuning.emotions.${value || "same"}`) }));
  const effectOptions = SOUND_EFFECTS.map((value) => ({ value, label: t(`tuning.effects.${value || "none"}`) }));

  return (
    <div className={styles.tuning}>
      <div className={styles.pair}>
        <ChoiceField
          label={t("tuning.emotion")}
          value={config.emotion}
          options={emotionOptions}
          onChange={(emotion) => onChange({ emotion })}
        />
        <ChoiceField
          label={t("tuning.cheerEmotion")}
          value={config.cheerEmotion}
          options={cheerOptions}
          onChange={(cheerEmotion) => onChange({ cheerEmotion })}
        />
      </div>
      <p className={controls.hint}>{t("tuning.emotionHint")}</p>

      <div className={styles.actions}>
        <Button isSmall aria-expanded={isOpen} onClick={() => setIsOpen((open) => !open)}>
          {t(isOpen ? "tuning.less" : "tuning.more")}
        </Button>
        <Button isSmall disabled={!isTuned(config)} onClick={() => onChange(DEFAULT_TUNING)}>
          {t("tuning.reset")}
        </Button>
      </div>

      {isOpen && (
        <>
          <SliderField
            label={t("tuning.pitch")}
            value={config.pitch}
            {...PITCH_RANGE}
            valueText={signed(config.pitch)}
            onChange={(pitch) => onChange({ pitch })}
          />
          <SliderField
            label={t("tuning.modifyPitch")}
            value={config.modifyPitch}
            {...MODIFY_RANGE}
            valueText={signed(config.modifyPitch)}
            onChange={(modifyPitch) => onChange({ modifyPitch })}
          />
          <SliderField
            label={t("tuning.modifyIntensity")}
            value={config.modifyIntensity}
            {...MODIFY_RANGE}
            valueText={signed(config.modifyIntensity)}
            onChange={(modifyIntensity) => onChange({ modifyIntensity })}
          />
          <SliderField
            label={t("tuning.modifyTimbre")}
            value={config.modifyTimbre}
            {...MODIFY_RANGE}
            valueText={signed(config.modifyTimbre)}
            onChange={(modifyTimbre) => onChange({ modifyTimbre })}
          />
          <ChoiceField
            label={t("tuning.effect")}
            value={config.soundEffect}
            options={effectOptions}
            onChange={(soundEffect) => onChange({ soundEffect })}
          />
          <p className={controls.hint}>{t("tuning.moreHint")}</p>
          <PronunciationEditor
            entries={config.pronunciations}
            onChange={(pronunciations) => onChange({ pronunciations })}
          />
        </>
      )}
    </div>
  );
}
