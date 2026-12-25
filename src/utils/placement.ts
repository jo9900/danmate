import type { Caption, Place } from "../services/broadcast";

/** Every picture that is streamed has this shape. */
const PICTURE_RATIO = 16 / 9;
const REFERENCE_HEIGHT = 1080;
const REFERENCE_WIDTH = REFERENCE_HEIGHT * PICTURE_RATIO;
/** Texts are measured at this font size. */
const REFERENCE_FONT_SIZE = 100;
const SMALLEST_SHARE = 0.04;
/** One pixel of a 1920 by 1080 picture. */
export const PIXEL = { x: 1 / REFERENCE_WIDTH, y: 1 / REFERENCE_HEIGHT } as const;

export const WHOLE: Place = { x: 0, y: 0, width: 1, height: 1 };

export interface Size {
  width: number;
  height: number;
}

export type Corner = "nw" | "ne" | "sw" | "se";
export const CORNERS: readonly Corner[] = ["nw", "ne", "sw", "se"];

/** Lines an edge or a middle snapped to, as shares of the picture. */
export interface Guides {
  x: number | null;
  y: number | null;
}
export const NO_GUIDES: Guides = { x: null, y: null };

/** How close an edge has to be to snap, as shares of the picture. */
export interface SnapRange {
  x: number;
  y: number;
}

export interface Snapped {
  place: Place;
  guides: Guides;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

/** The largest centred area with the shape of `size`. The backend places pictures the same way. */
export function fitPlace(place: Place, size: Size): Place {
  const slope = (size.height / size.width) * PICTURE_RATIO;
  const width = Math.min(place.width, place.height / slope);
  const height = width * slope;
  return { x: place.x + (place.width - width) / 2, y: place.y + (place.height - height) / 2, width, height };
}

/** Where a text of the measured size stands. It grows away from the side it is aligned to. */
export function holdText(place: Place, caption: Caption, size: Size): Place {
  const scale = caption.fontSize / REFERENCE_FONT_SIZE;
  const natural = { width: size.width * scale * PIXEL.x, height: size.height * scale * PIXEL.y };
  const shrink = Math.min(1, 1 / Math.max(natural.width, natural.height));
  const [width, height] = [natural.width * shrink, natural.height * shrink];
  const starts = {
    left: place.x,
    center: place.x + (place.width - width) / 2,
    right: place.x + place.width - width,
  };
  return { x: clamp(starts[caption.alignment], 0, 1 - width), y: clamp(place.y, 0, 1 - height), width, height };
}

/** Moves an area without letting it leave the picture. */
export function movePlace(place: Place, dx: number, dy: number): Place {
  return {
    ...place,
    x: clamp(place.x + dx, 0, 1 - place.width),
    y: clamp(place.y + dy, 0, 1 - place.height),
  };
}

export function centerPlace(place: Place): Place {
  return { ...place, x: (1 - place.width) / 2, y: (1 - place.height) / 2 };
}

/** The corner that stays where it is, and the space from there to the edge of the picture. */
function anchorOf(place: Place, corner: Corner) {
  const isWest = corner.endsWith("w");
  const isNorth = corner.startsWith("n");
  const x = isWest ? place.x + place.width : place.x;
  const y = isNorth ? place.y + place.height : place.y;
  return { isWest, isNorth, x, y, roomX: isWest ? x : 1 - x, roomY: isNorth ? y : 1 - y };
}

/** Drags one corner; the opposite one stays. */
export function resizePlace(place: Place, corner: Corner, dx: number, dy: number, keepsShape: boolean): Place {
  const anchor = anchorOf(place, corner);
  let width = place.width + (anchor.isWest ? -dx : dx);
  let height = place.height + (anchor.isNorth ? -dy : dy);
  if (keepsShape) {
    const [byWidth, byHeight] = [width / place.width, height / place.height];
    const wanted = Math.abs(byWidth - 1) > Math.abs(byHeight - 1) ? byWidth : byHeight;
    const smallest = SMALLEST_SHARE / Math.max(place.width, place.height);
    const scale = Math.min(Math.max(wanted, smallest), anchor.roomX / place.width, anchor.roomY / place.height);
    [width, height] = [place.width * scale, place.height * scale];
  } else {
    width = clamp(width, SMALLEST_SHARE, anchor.roomX);
    height = clamp(height, SMALLEST_SHARE, anchor.roomY);
  }
  return {
    x: anchor.isWest ? anchor.x - width : anchor.x,
    y: anchor.isNorth ? anchor.y - height : anchor.y,
    width,
    height,
  };
}

interface Snap {
  line: number;
  offset: number;
}

function findSnap(edges: readonly number[], lines: readonly number[], range: number): Snap | null {
  let best: Snap | null = null;
  for (const line of lines) {
    for (const edge of edges) {
      const offset = line - edge;
      if (Math.abs(offset) <= Math.abs(best?.offset ?? range)) best = { line, offset };
    }
  }
  return best;
}

const linesOf = (start: number, length: number) => [start, start + length / 2, start + length];

function snapLines(others: readonly Place[]) {
  return {
    x: [0, 0.5, 1, ...others.flatMap((other) => linesOf(other.x, other.width))],
    y: [0, 0.5, 1, ...others.flatMap((other) => linesOf(other.y, other.height))],
  };
}

/** Moves an area so that a side or its middle meets the picture or another area close by. */
export function snapMove(place: Place, others: readonly Place[], range: SnapRange): Snapped {
  const lines = snapLines(others);
  const x = findSnap(linesOf(place.x, place.width), lines.x, range.x);
  const y = findSnap(linesOf(place.y, place.height), lines.y, range.y);
  return {
    place: movePlace(place, x?.offset ?? 0, y?.offset ?? 0),
    guides: { x: x?.line ?? null, y: y?.line ?? null },
  };
}

/** Resizes further or less far so that the dragged sides meet the picture or another area close by. */
export function snapResize(
  place: Place,
  corner: Corner,
  others: readonly Place[],
  range: SnapRange,
  keepsShape: boolean,
): Snapped {
  const { isWest, isNorth } = anchorOf(place, corner);
  const lines = snapLines(others);
  const x = findSnap([isWest ? place.x : place.x + place.width], lines.x, range.x);
  const y = keepsShape && x ? null : findSnap([isNorth ? place.y : place.y + place.height], lines.y, range.y);
  if (!x && !y) return { place, guides: NO_GUIDES };
  return {
    place: resizePlace(place, corner, x?.offset ?? 0, y?.offset ?? 0, keepsShape),
    guides: { x: x?.line ?? null, y: y?.line ?? null },
  };
}
