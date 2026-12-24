import { useTranslation } from "react-i18next";
import { ChoiceList, type ChoiceItem } from "../../components/ChoiceList";
import { Dialog } from "../../components/Dialog";
import { useSounds, type NewSound } from "../../hooks/useBroadcastChoices";
import { useSources } from "../../hooks/useSources";
import { isSameInput } from "../../utils/broadcast";

interface SoundPickerProps {
  onClose: () => void;
}

/** Programs, microphones, virtual sound cards and outputs. Stays open so that several can be added. */
export function SoundPicker({ onClose }: SoundPickerProps) {
  const { t } = useTranslation("broadcast");
  const sources = useSources();
  const { sounds, add } = useSounds();

  const toItem = (key: string, sound: NewSound, sub?: string): ChoiceItem => {
    const isAdded = sounds.some((other) => isSameInput(other.input, sound.input));
    const tag = isAdded ? t("addSound.added") : undefined;
    return { key, title: sound.label, sub, tag, isDisabled: isAdded, onChoose: () => add(sound) };
  };
  const programs = (hasSound: boolean) =>
    (sources?.programs ?? [])
      .filter((item) => item.hasSound === hasSound)
      .map(({ program, label }) =>
        toItem(program, { input: { kind: "program", program }, label, isOutput: false }, program),
      );
  const devices = (isOutput: boolean) =>
    (sources?.devices ?? [])
      .filter((device) => device.isOutput === isOutput)
      .map(({ id, name }) => toItem(id, { input: { kind: "device", deviceId: id }, label: name, isOutput }));
  const ownVoice: NewSound = { input: { kind: "danmate" }, label: t("addSound.danmate"), isOutput: false };

  return (
    <Dialog title={t("addSound.title")} hint={t("addSound.hint")} onClose={onClose}>
      <ChoiceList
        heading={t("addSound.sounding")}
        items={programs(true)}
        emptyText={t(sources ? "addSound.nothingSounding" : "picker.loading")}
      />
      <ChoiceList heading={t("addSound.inputs")} items={devices(false)} />
      <ChoiceList heading={t("addSound.own")} items={[toItem("danmate", ownVoice, t("addSound.danmateSub"))]} />
      <ChoiceList heading={t("addSound.otherPrograms")} items={programs(false)} />
      <ChoiceList heading={t("addSound.outputs")} items={devices(true)} />
    </Dialog>
  );
}
