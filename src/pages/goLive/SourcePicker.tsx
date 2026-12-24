import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { ChoiceList, type ChoiceItem } from "../../components/ChoiceList";
import { Dialog } from "../../components/Dialog";
import { Icon } from "../../components/Icon";
import { useImageImport } from "../../hooks/useImageImport";
import { useCurrentScene, useSceneEditor } from "../../hooks/useSceneEditor";
import { useSources } from "../../hooks/useSources";
import type { SavedPicture } from "../../utils/broadcast";
import { createText, createWidget, WIDGET_KINDS, type ItemContent } from "../../utils/scenes";
import styles from "./SourcePicker.module.css";

interface SourcePickerProps {
  /** The item that gets another window or screen. Without one, something new is added. */
  replacedId: string | null;
  onClose: () => void;
}

/** Every open window, every screen, and what can stand on top of them. One click adds it to the scene. */
export function SourcePicker({ replacedId, onClose }: SourcePickerProps) {
  const { t } = useTranslation("broadcast");
  const sources = useSources();
  const scene = useCurrentScene();
  const { add, replace } = useSceneEditor();
  const imageImport = useImageImport();
  const isNew = replacedId === null;

  const addContent = (content: ItemContent, handle?: number) => {
    if (replacedId === null) add(content, handle);
    else replace(replacedId, content, handle);
    onClose();
  };
  const addImage = () => void imageImport.pick().then((content) => content && addContent(content));
  const choose = (choice: SavedPicture, handle?: number) => addContent({ kind: "capture", choice }, handle);

  const windows = (sources?.windows ?? []).map<ChoiceItem>(({ handle, program, title }) => ({
    key: String(handle),
    title,
    sub: program,
    onChoose: () => choose({ kind: "window", program, title }, handle),
  }));
  const screens = (sources?.screens ?? []).map<ChoiceItem>(({ name, width, height }, index) => ({
    key: name,
    title: t("picker.screen", { number: index + 1 }),
    sub: t("picker.screenSize", { width, height }),
    onChoose: () => choose({ kind: "screen", name }),
  }));
  const freeWidgets = WIDGET_KINDS.filter((kind) => !scene?.items.some((item) => item.content.kind === kind));

  return (
    <Dialog title={t(isNew ? "addSource.title" : "picker.title")} hint={t("picker.hint")} onClose={onClose}>
      {isNew && (
        <div className={styles.kinds}>
          <Button onClick={addImage}>
            <Icon name="image" size={17} />
            {t("addSource.image")}
          </Button>
          <Button onClick={() => addContent(createText(t("addSource.sampleText")))}>
            <Icon name="text" size={17} />
            {t("addSource.text")}
          </Button>
          {freeWidgets.map((kind) => (
            <Button key={kind} onClick={() => addContent(createWidget(kind))}>
              <Icon name={kind} size={17} />
              {t(`widgets.${kind}.title`)}
            </Button>
          ))}
        </div>
      )}
      {imageImport.hasFailed && (
        <p className={styles.failure} role="alert">
          {t("addSource.imageFailed")}
        </p>
      )}
      <ChoiceList
        heading={t("picker.windows")}
        items={windows}
        emptyText={t(sources ? "picker.noWindows" : "picker.loading")}
      />
      <ChoiceList heading={t("picker.screens")} items={screens} />
    </Dialog>
  );
}
