// The sidebar entries of S000, in their groups and order (S002-R1). An
// entry is shown only once its feature exists in the build (S002-R2); each
// later spec sets `available` for its own entry.
import type { TextKey } from '../i18n/index.ts';

export type EntryId = 'quick-drop' | 'tools' | 'projects' | 'library' | 'workflows' | 'queue' | 'engines' | 'settings';
export type GroupId = 'make' | 'organize' | 'automate' | 'bottom';

export type Entry = { id: EntryId; group: GroupId; label: TextKey; available: boolean };
export type Group = { id: GroupId; label: TextKey | null };

export const GROUPS: Group[] = [
  { id: 'make', label: 'group.make' },
  { id: 'organize', label: 'group.organize' },
  { id: 'automate', label: 'group.automate' },
  // The entries S000 calls "always there", at the bottom, with no heading.
  { id: 'bottom', label: null },
];

export const ENTRIES: Entry[] = [
  { id: 'quick-drop', group: 'make', label: 'entry.quick-drop', available: false },
  { id: 'tools', group: 'make', label: 'entry.tools', available: false },
  { id: 'projects', group: 'organize', label: 'entry.projects', available: false },
  { id: 'library', group: 'organize', label: 'entry.library', available: false },
  { id: 'workflows', group: 'automate', label: 'entry.workflows', available: false },
  { id: 'queue', group: 'bottom', label: 'entry.queue', available: false },
  { id: 'engines', group: 'bottom', label: 'entry.engines', available: false },
  { id: 'settings', group: 'bottom', label: 'entry.settings', available: true },
];

/** The screen the app opens on (S002-R16: Settings while it is the only one). */
export const OPENING_ENTRY: EntryId = 'settings';
