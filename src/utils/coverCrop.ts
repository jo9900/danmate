/** Size of the picture handed to Bilibili: its cover shape is 4:3. */
export const COVER_WIDTH = 720;
export const COVER_HEIGHT = 540;
export const MIN_ZOOM = 1;
export const MAX_ZOOM = 4;

export interface Size {
  width: number;
  height: number;
}

/** What part of a picture becomes the cover. The centre is relative to the picture, from 0 to 1. */
export interface Crop {
  zoom: number;
  centerX: number;
  centerY: number;
}

export interface CropRect extends Size {
  x: number;
  y: number;
}

export const CENTERED: Crop = { zoom: MIN_ZOOM, centerX: 0.5, centerY: 0.5 };

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), max);

/** Size of the cropped part in picture pixels. Zoom 1 is the largest 4:3 part that fits. */
function croppedSize(picture: Size, zoom: number): Size {
  const scale = Math.min(picture.width / COVER_WIDTH, picture.height / COVER_HEIGHT) / zoom;
  return { width: COVER_WIDTH * scale, height: COVER_HEIGHT * scale };
}

/** Keeps the zoom in range and the cropped part inside the picture. */
export function fitCrop(picture: Size, crop: Crop): Crop {
  const zoom = clamp(crop.zoom, MIN_ZOOM, MAX_ZOOM);
  const size = croppedSize(picture, zoom);
  const halfX = size.width / picture.width / 2;
  const halfY = size.height / picture.height / 2;
  return {
    zoom,
    centerX: clamp(crop.centerX, halfX, 1 - halfX),
    centerY: clamp(crop.centerY, halfY, 1 - halfY),
  };
}

export function cropRect(picture: Size, crop: Crop): CropRect {
  const fitted = fitCrop(picture, crop);
  const size = croppedSize(picture, fitted.zoom);
  return {
    x: fitted.centerX * picture.width - size.width / 2,
    y: fitted.centerY * picture.height - size.height / 2,
    ...size,
  };
}

/** Moves the picture under the frame by a share of the frame's size; right and down are positive. */
export function panCrop(picture: Size, crop: Crop, byX: number, byY: number): Crop {
  const size = croppedSize(picture, crop.zoom);
  return fitCrop(picture, {
    ...crop,
    centerX: crop.centerX - (byX * size.width) / picture.width,
    centerY: crop.centerY - (byY * size.height) / picture.height,
  });
}

/** True when the cropped part has to be enlarged to become the cover. */
export function isTooSmall(picture: Size, crop: Crop): boolean {
  return Math.round(cropRect(picture, crop).width) < COVER_WIDTH;
}
