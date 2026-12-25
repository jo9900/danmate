import { useCallback, useRef, type ChangeEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { ErrorNotice } from "../../components/ErrorNotice";
import { Slider } from "../../components/Slider";
import { useCoverDraft } from "../../hooks/useCoverDraft";
import { fitCrop, isTooSmall, MAX_ZOOM, MIN_ZOOM } from "../../utils/coverCrop";
import { CoverCropper } from "./CoverCropper";
import styles from "./CoverDialog.module.css";

const PICTURE_TYPES = "image/jpeg,image/png,image/webp";
const PERCENT = 100;

interface CoverDialogProps {
  onClose: () => void;
}

/** Pick a picture, choose which part to use, then upload it as the room's cover. */
export function CoverDialog({ onClose }: CoverDialogProps) {
  const { t } = useTranslation("live");
  const inputRef = useRef<HTMLInputElement>(null);
  const { picture, crop, setCrop, choose, hasBadFile, isUploading, error, upload } = useCoverDraft(onClose);
  const size = picture && { width: picture.naturalWidth, height: picture.naturalHeight };

  // Closing while the upload runs would hide whether the cover was changed.
  const close = useCallback(() => {
    if (!isUploading) onClose();
  }, [isUploading, onClose]);

  const pickFile = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    // Cleared so that picking the same file again counts as a change.
    event.target.value = "";
    if (file) choose(file);
  };

  return (
    <Dialog title={t("cover.dialogTitle")} hint={t("cover.dialogHint")} onClose={close}>
      <input ref={inputRef} type="file" accept={PICTURE_TYPES} hidden onChange={pickFile} />
      {picture && size ? (
        <>
          <CoverCropper picture={picture} crop={crop} isDisabled={isUploading} onChange={setCrop} />
          <Slider
            label={t("cover.zoom")}
            min={MIN_ZOOM * PERCENT}
            max={MAX_ZOOM * PERCENT}
            value={Math.round(crop.zoom * PERCENT)}
            valueText={`${Math.round(crop.zoom * PERCENT)}%`}
            onChange={(percent) => {
              if (!isUploading) setCrop(fitCrop(size, { ...crop, zoom: percent / PERCENT }));
            }}
          />
          {isTooSmall(size, crop) && <span role="status">{t("cover.tooSmall")}</span>}
        </>
      ) : (
        <button type="button" className={styles.empty} onClick={() => inputRef.current?.click()}>
          {t("cover.pick")}
        </button>
      )}
      {hasBadFile && (
        <span className={styles.problem} role="alert">
          {t("cover.badFile")}
        </span>
      )}
      {error ? (
        <ErrorNotice error={error} context={t("cover.failed")} />
      ) : (
        <span className={styles.note}>{t("cover.reviewNote")}</span>
      )}
      {picture && (
        <div className={styles.buttons}>
          <Button disabled={isUploading} onClick={() => inputRef.current?.click()}>
            {t("cover.pickAnother")}
          </Button>
          <Button variant="primary" disabled={isUploading} onClick={upload}>
            {t(isUploading ? "cover.uploading" : "cover.upload")}
          </Button>
        </div>
      )}
    </Dialog>
  );
}
