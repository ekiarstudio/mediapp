// What is at a place of the window, for a drag or a drop (S018-R6, R33).
import type { DropPlace } from '../tools/types.ts';

/** The tile under a place given in pixels of the window; none elsewhere. */
export function tileAt(x: number, y: number): string | null {
  // The core counts physical pixels; the page counts its own.
  const scale = window.devicePixelRatio || 1;
  const under = document.elementFromPoint?.(x / scale, y / scale);
  return under?.closest<HTMLElement>('[data-tile]')?.dataset.tile ?? null;
}

export function placeAt(x: number, y: number, elsewhere: DropPlace): DropPlace {
  const recipe = tileAt(x, y);
  return recipe === null ? elsewhere : { recipe };
}
