import { useTranslation } from "react-i18next";
import { ChoiceList, type ChoiceItem } from "../../components/ChoiceList";
import { Dialog } from "../../components/Dialog";
import { usePicture } from "../../hooks/useBroadcastChoices";
import { useSources } from "../../hooks/useSources";
import { useBroadcastStore } from "../../stores/broadcastStore";
import type { SavedPicture } from "../../utils/broadcast";

interface PicturePickerProps {
  onClose: () => void;
}

/** Every open window and every screen; one click shows it in the preview. */
export function PicturePicker({ onClose }: PicturePickerProps) {
  const { t } = useTranslation("broadcast");
  const sources = useSources();
  const [picture, setPicture] = usePicture();
  const pickedHandle = useBroadcastStore((state) => state.pickedHandle);
  const setPickedHandle = useBroadcastStore((state) => state.setPickedHandle);

  const choose = (choice: SavedPicture, handle: number | null) => {
    setPickedHandle(handle);
    setPicture(choice);
    onClose();
  };

  const windows = (sources?.windows ?? []).map<ChoiceItem>(({ handle, program, title }) => ({
    key: String(handle),
    title,
    sub: program,
    isMarked: picture?.kind === "window" && pickedHandle === handle,
    onChoose: () => choose({ kind: "window", program, title }, handle),
  }));
  const screens = (sources?.screens ?? []).map<ChoiceItem>(({ name, width, height }, index) => ({
    key: name,
    title: t("picker.screen", { number: index + 1 }),
    sub: t("picker.screenSize", { width, height }),
    isMarked: picture?.kind === "screen" && picture.name === name,
    onChoose: () => choose({ kind: "screen", name }, null),
  }));

  return (
    <Dialog title={t("picker.title")} hint={t("picker.hint")} onClose={onClose}>
      <ChoiceList
        heading={t("picker.windows")}
        items={windows}
        emptyText={t(sources ? "picker.noWindows" : "picker.loading")}
      />
      <ChoiceList heading={t("picker.screens")} items={screens} />
    </Dialog>
  );
}
