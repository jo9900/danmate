import { useTranslation } from "react-i18next";
import { Panel } from "../../../components/Panel";
import { useVoiceStore } from "../store";
import { SliderField } from "./SliderField";

const MAX_VOLUME = 100;

export function VoiceVolumePanel() {
  const { t } = useTranslation("voice");
  const volume = useVoiceStore((state) => state.settings.volume);
  const setVolume = useVoiceStore((state) => state.setVolume);

  return (
    <Panel title={t("volume.title")}>
      <SliderField
        label={t("volume.readAloud")}
        value={volume}
        min={0}
        max={MAX_VOLUME}
        step={1}
        valueText={String(volume)}
        onChange={setVolume}
      />
    </Panel>
  );
}
