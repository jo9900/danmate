import { COVER_HEIGHT, COVER_WIDTH, cropRect, type Crop } from "../utils/coverCrop";

const JPEG_MIME = "image/jpeg";
/** Must not exceed the limit the backend checks (`MAX_COVER_BYTES`). */
const MAX_COVER_BYTES = 256 * 1024;
const QUALITIES = [0.95, 0.9, 0.85, 0.75, 0.65, 0.5, 0.35];
/** Shows through where the picture is transparent. */
const BACKDROP = "#ffffff";

/** Bytes behind a base64 text. */
function decodedLength(base64: string): number {
  const padding = /=*$/.exec(base64)?.[0].length ?? 0;
  return (base64.length * 3) / 4 - padding;
}

/** Decodes a picture address. Rejects when it is not a usable picture. */
export async function loadPicture(url: string): Promise<HTMLImageElement> {
  const picture = new Image();
  picture.src = url;
  await picture.decode();
  if (picture.naturalWidth === 0 || picture.naturalHeight === 0) throw new Error("picture has no size");
  return picture;
}

/** Cuts out the cover and returns it as a base64-encoded JPEG in the best quality that fits the limit. */
export function encodeCover(picture: HTMLImageElement, crop: Crop): string {
  const canvas = document.createElement("canvas");
  canvas.width = COVER_WIDTH;
  canvas.height = COVER_HEIGHT;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d canvas");
  context.fillStyle = BACKDROP;
  context.fillRect(0, 0, COVER_WIDTH, COVER_HEIGHT);
  context.imageSmoothingQuality = "high";
  const part = cropRect({ width: picture.naturalWidth, height: picture.naturalHeight }, crop);
  context.drawImage(picture, part.x, part.y, part.width, part.height, 0, 0, COVER_WIDTH, COVER_HEIGHT);
  for (const quality of QUALITIES) {
    const encoded = canvas.toDataURL(JPEG_MIME, quality).split(",")[1] ?? "";
    if (encoded.length > 0 && decodedLength(encoded) <= MAX_COVER_BYTES) return encoded;
  }
  throw new Error("cover does not fit the size limit");
}
