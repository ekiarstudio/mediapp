// The area a crop keeps (S018-R13, R14). `area` is the twin of
// `Crop::area` in crates/ffmpeg/src/steps.rs: both are tested with the
// cases of tests/fixtures/crop-areas.json, so what is drawn is what is cut.
import type { Crop, Shape } from './types.ts';

export type Area = { x: number; y: number; width: number; height: number };
export type Size = { width: number; height: number };
export const CORNERS = ['nw', 'ne', 'sw', 'se'] as const;
export type Corner = (typeof CORNERS)[number];

/** The smallest side of a crop. */
export const LEAST = 16;

const clamp = (value: number, least: number, most: number) => Math.min(Math.max(value, least), most);
const evenBelow = (value: number) => Math.floor((value + 1e-6) / 2) * 2;
const evenNear = (value: number) => Math.round(value / 2) * 2;

/** Width over height; none for a free crop. */
export function ratio(shape: Shape): number | null {
  if (shape === 'free') return null;
  const [a, b] = shape.split(':').map(Number);
  return a / b;
}

/** The largest area of a shape inside the picture, not rounded. */
function largest(shape: Shape, { width, height }: Size): Size {
  const held = ratio(shape);
  if (held === null) return { width, height };
  return { width: Math.min(width, height * held), height: Math.min(height, width / held) };
}

/** The pixels kept, with even sides and place; null when none can be. */
export function area(crop: Crop, size: Size): Area | null {
  const most = largest(crop.shape, size);
  const room = { width: evenBelow(most.width), height: evenBelow(most.height) };
  if (room.width < LEAST || room.height < LEAST) return null;
  let width: number;
  let height: number;
  if (crop.shape === 'free') {
    width = evenNear(crop.width * size.width);
    height = evenNear(crop.height * size.height);
  } else {
    const share = Math.max(crop.width, LEAST / most.width, LEAST / most.height);
    width = evenBelow(most.width * share);
    height = evenBelow(most.height * share);
  }
  width = clamp(width, LEAST, room.width);
  height = clamp(height, LEAST, room.height);
  const place = (centre: number, side: number, kept: number) =>
    clamp(evenNear(centre * side - kept / 2), 0, evenBelow(side - kept));
  return { x: place(crop.x, size.width, width), y: place(crop.y, size.height, height), width, height };
}

/** The crop that keeps these pixels of a picture of this size. */
export function cropOf(shape: Shape, kept: Area, size: Size): Crop {
  const most = largest(shape, size);
  const share = (value: number) => clamp(value, 0, 1);
  return {
    shape,
    x: share((kept.x + kept.width / 2) / size.width),
    y: share((kept.y + kept.height / 2) / size.height),
    width: share(kept.width / most.width),
    height: shape === 'free' ? share(kept.height / size.height) : 1,
  };
}

/** The area moved by these pixels, kept inside the picture. */
export function moved(shape: Shape, from: Area, size: Size, dx: number, dy: number): Crop {
  const x = clamp(evenNear(from.x + dx), 0, evenBelow(size.width - from.width));
  const y = clamp(evenNear(from.y + dy), 0, evenBelow(size.height - from.height));
  return cropOf(shape, { ...from, x, y }, size);
}

/** The area with one corner moved and the opposite one in its place. */
export function resized(shape: Shape, from: Area, size: Size, corner: Corner, dx: number, dy: number): Crop {
  const west = corner.endsWith('w');
  const north = corner.startsWith('n');
  // The room from the corner that stays to the picture's sides.
  const wide = west ? from.x + from.width : size.width - from.x;
  const tall = north ? from.y + from.height : size.height - from.y;
  let width = from.width + (west ? -dx : dx);
  let height = from.height + (north ? -dy : dy);
  const held = ratio(shape);
  if (held === null) {
    width = evenNear(clamp(width, LEAST, evenBelow(wide)));
    height = evenNear(clamp(height, LEAST, evenBelow(tall)));
  } else {
    // The side that moved more leads; the other follows the shape.
    if (Math.abs(height - from.height) * held > Math.abs(width - from.width)) width = height * held;
    const least = Math.max(LEAST, LEAST * held);
    width = evenNear(clamp(width, least, Math.max(least, Math.min(wide, tall * held))));
    height = evenBelow(width / held);
  }
  const x = west ? from.x + from.width - width : from.x;
  const y = north ? from.y + from.height - height : from.y;
  return cropOf(shape, { x, y, width, height }, size);
}

/** The crop held to another shape, with the same centre (S018-R13). */
export function reshaped(crop: Crop, shape: Shape, size: Size | null): Crop {
  const now = size && area(crop, size);
  if (!now || !size) return { shape, x: crop.x, y: crop.y, width: 1, height: 1 };
  if (shape === 'free') return cropOf('free', now, size);
  return { shape, x: crop.x, y: crop.y, width: 1, height: 1 };
}
