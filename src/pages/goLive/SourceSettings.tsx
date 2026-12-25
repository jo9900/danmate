import type { ChangeEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { SegmentedControl } from "../../components/SegmentedControl";
import { Slider } from "../../components/Slider";
import { useImageImport } from "../../hooks/useImageImport";
import { useSceneEditor, useSelectedItem } from "../../hooks/useSceneEditor";
import { useTestAlert } from "../../hooks/useTestAlert";
import type { Alignment, Caption } from "../../services/broadcast";
import { useBroadcastStore } from "../../stores/broadcastStore";
import { useSessionStore } from "../../stores/sessionStore";
import { fromHexColor, toHexColor } from "../../utils/color";
import { centerPlace, WHOLE } from "../../utils/placement";
import { boxOf, FONT_RANGE, isWidget, TEXT_RANGE, type SceneItem } from "../../utils/scenes";
import styles from "./SourceSettings.module.css";

const ALIGNMENTS: readonly Alignment[] = ["left", "center", "right"];
const LONGEST_TEXT = 300;

interface ItemProps {
  item: SceneItem;
}

interface CaptionFieldsProps {
  id: string;
  caption: Caption;
}

function CaptionFields({ id, caption }: CaptionFieldsProps) {
  const { t } = useTranslation("broadcast");
  const { change } = useSceneEditor();
  // Letters typed one after another, or one drag of a slider, are undone together.
  const set = (patch: Partial<Caption>) =>
    change(id, { content: { kind: "text", caption: { ...caption, ...patch } } }, `${Object.keys(patch)[0]} ${id}`);
  const setColor = (event: ChangeEvent<HTMLInputElement>) => set({ color: fromHexColor(event.target.value) });

  return (
    <>
      <textarea
        className={styles.text}
        aria-label={t("text.content")}
        placeholder={t("text.placeholder")}
        rows={2}
        maxLength={LONGEST_TEXT}
        value={caption.text}
        onChange={(event) => set({ text: event.target.value })}
      />
      <Slider
        label={t("widgets.fontSize")}
        valueText={String(Math.round(caption.fontSize))}
        value={Math.round(caption.fontSize)}
        min={TEXT_RANGE.min}
        max={TEXT_RANGE.max}
        onChange={(fontSize) => set({ fontSize })}
      />
      <div className={styles.line}>
        <label className={styles.color}>
          {t("text.color")}
          <input type="color" value={toHexColor(caption.color)} onChange={setColor} />
        </label>
        <SegmentedControl
          label={t("text.alignment")}
          options={ALIGNMENTS.map((value) => ({ value, label: t(`text.${value}`) }))}
          value={caption.alignment}
          onChange={(alignment) => set({ alignment })}
        />
        <Button isSmall aria-pressed={caption.isBold} onClick={() => set({ isBold: !caption.isBold })}>
          {t("text.bold")}
        </Button>
        <Button isSmall aria-pressed={caption.hasBacking} onClick={() => set({ hasBacking: !caption.hasBacking })}>
          {t("text.backing")}
        </Button>
      </div>
    </>
  );
}

function WidgetFields({ item }: ItemProps) {
  const { t } = useTranslation("broadcast");
  const { change } = useSceneEditor();
  const isLive = useSessionStore((state) => state.isLive);
  const testAlert = useTestAlert();
  const { content } = item;
  if (!isWidget(content)) return null;
  return (
    <>
      <p className={styles.note}>{t(`widgets.${content.kind}.sub`)}</p>
      <Slider
        label={t("widgets.fontSize")}
        valueText={String(content.fontSize)}
        value={content.fontSize}
        min={FONT_RANGE.min}
        max={FONT_RANGE.max}
        onChange={(fontSize) => change(item.id, { content: { ...content, fontSize } }, `fontSize ${item.id}`)}
      />
      {content.kind !== "goal" && (
        <div className={styles.line}>
          <Button isSmall disabled={isLive} onClick={testAlert.send}>
            {t("widgets.test")}
          </Button>
        </div>
      )}
      {testAlert.hasFailed && <p className={styles.note}>{t("widgets.testFailed")}</p>}
    </>
  );
}

function PlaceButtons({ item }: ItemProps) {
  const { t } = useTranslation("broadcast");
  const { change } = useSceneEditor();
  const part = useBroadcastStore((state) => state.status?.parts.find(({ id }) => id === item.id));
  const isShaped = item.content.kind === "capture" || item.content.kind === "image";
  return (
    <div className={styles.line}>
      {isShaped && (
        <Button isSmall disabled={item.isLocked} onClick={() => change(item.id, { place: WHOLE })}>
          {t("sources.fill")}
        </Button>
      )}
      <Button
        isSmall
        disabled={item.isLocked}
        onClick={() => change(item.id, { place: centerPlace(boxOf(item, part)) })}
      >
        {t("sources.center")}
      </Button>
    </div>
  );
}

interface SourceSettingsProps {
  /** Picks another window or screen for the item. */
  onReplace: (itemId: string) => void;
}

/** Settings of the selected item. */
export function SourceSettings({ onReplace }: SourceSettingsProps) {
  const { t } = useTranslation("broadcast");
  const item = useSelectedItem();
  const { replace } = useSceneEditor();
  const imageImport = useImageImport();
  if (!item) return <p className={styles.hint}>{t("sources.hint")}</p>;

  const { content } = item;
  const replaceImage = () => void imageImport.pick().then((picked) => picked && replace(item.id, picked));
  return (
    <div className={styles.fields}>
      {content.kind === "text" && <CaptionFields id={item.id} caption={content.caption} />}
      {isWidget(content) && <WidgetFields item={item} />}
      {content.kind === "capture" && (
        <div className={styles.line}>
          <Button isSmall onClick={() => onReplace(item.id)}>
            {t("sources.otherWindow")}
          </Button>
        </div>
      )}
      {content.kind === "image" && (
        <div className={styles.line}>
          <Button isSmall onClick={replaceImage}>
            {t("sources.otherImage")}
          </Button>
        </div>
      )}
      {imageImport.hasFailed && <p className={styles.note}>{t("addSource.imageFailed")}</p>}
      <PlaceButtons item={item} />
      <p className={styles.note}>{t(item.isLocked ? "sources.lockedHint" : "sources.keysHint")}</p>
    </div>
  );
}
