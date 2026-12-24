import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { addBroadcastImage } from "../services/broadcast";
import { pickImagePath } from "../services/dialogs";
import type { ItemContent } from "../utils/scenes";

interface ImageImport {
  hasFailed: boolean;
  /** Lets the user pick a picture file. Null when they cancel or the file cannot be used. */
  pick: () => Promise<ItemContent | null>;
}

export function useImageImport(): ImageImport {
  const { t } = useTranslation("broadcast");
  const [hasFailed, setHasFailed] = useState(false);

  const pick = useCallback(async (): Promise<ItemContent | null> => {
    setHasFailed(false);
    try {
      const path = await pickImagePath(t("addSource.imageFiles"));
      if (!path) return null;
      const file = await addBroadcastImage(path);
      return { kind: "image", file, name: path.split(/[\\/]/).at(-1) ?? path };
    } catch {
      setHasFailed(true);
      return null;
    }
  }, [t]);

  return { hasFailed, pick };
}
