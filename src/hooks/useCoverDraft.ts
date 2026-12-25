import { useCallback, useEffect, useState } from "react";
import { encodeCover, loadPicture } from "../services/coverImage";
import type { CommandError } from "../services/commandError";
import { useCoverStore } from "../stores/coverStore";
import { CENTERED, type Crop } from "../utils/coverCrop";

interface CoverDraft {
  picture: HTMLImageElement | null;
  crop: Crop;
  setCrop: (crop: Crop) => void;
  choose: (file: File) => void;
  hasBadFile: boolean;
  isUploading: boolean;
  error: CommandError | null;
  upload: () => void;
}

/** A picked picture on its way to becoming the cover. Nothing leaves the computer before `upload`. */
export function useCoverDraft(onDone: () => void): CoverDraft {
  const submit = useCoverStore((state) => state.submit);
  const [picture, setPicture] = useState<HTMLImageElement | null>(null);
  const [crop, setCrop] = useState<Crop>(CENTERED);
  const [hasBadFile, setHasBadFile] = useState(false);
  const [isUploading, setIsUploading] = useState(false);
  const [error, setError] = useState<CommandError | null>(null);

  useEffect(() => {
    if (picture) return () => URL.revokeObjectURL(picture.src);
  }, [picture]);

  const choose = useCallback((file: File) => {
    const url = URL.createObjectURL(file);
    setHasBadFile(false);
    setError(null);
    loadPicture(url)
      .then((loaded) => {
        setCrop(CENTERED);
        setPicture(loaded);
      })
      .catch(() => {
        URL.revokeObjectURL(url);
        setHasBadFile(true);
      });
  }, []);

  const upload = useCallback(() => {
    if (!picture) return;
    let image: string;
    try {
      image = encodeCover(picture, crop);
    } catch {
      return setHasBadFile(true);
    }
    setIsUploading(true);
    setError(null);
    void submit(image).then((failure) => {
      setIsUploading(false);
      if (failure) setError(failure);
      else onDone();
    });
  }, [picture, crop, submit, onDone]);

  return { picture, crop, setCrop, choose, hasBadFile, isUploading, error, upload };
}
