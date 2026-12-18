// Which jobs of a batch show their folder (S010-R26): the ones whose source
// name another source of the same list also has, so two files called
// clip.mp4 can be told apart.
import type { Slot } from './types.ts';

/** The numbers (`slot`) of the slots whose name is shared. */
export function slotsNeedingFolder(slots: readonly Pick<Slot, 'slot' | 'name'>[]): Set<number> {
  const counts = new Map<string, number>();
  for (const { name } of slots) counts.set(name, (counts.get(name) ?? 0) + 1);
  return new Set(slots.filter(({ name }) => (counts.get(name) ?? 0) > 1).map(({ slot }) => slot));
}
