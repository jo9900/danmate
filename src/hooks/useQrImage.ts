import { useEffect, useState } from "react";
import QRCode from "qrcode";

const QR_IMAGE_SIZE = 440;

/** A QR code image (data URL) for the given text; null while it renders or when it cannot. */
export function useQrImage(text: string | null): string | null {
  const [image, setImage] = useState<string | null>(null);

  useEffect(() => {
    setImage(null);
    if (!text) return;
    let isCancelled = false;
    QRCode.toDataURL(text, { margin: 1, width: QR_IMAGE_SIZE })
      .then((dataUrl) => {
        if (!isCancelled) setImage(dataUrl);
      })
      .catch(() => undefined);
    return () => {
      isCancelled = true;
    };
  }, [text]);

  return image;
}
