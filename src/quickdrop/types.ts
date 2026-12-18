// What the core tells the interface about Quick Drop (spec 010), as it
// sends it: codes, never English text, so the language of the moment is used
// when a text is shown (S003-R21).

import { translate, type Language, type TextKey } from '../i18n/index.ts';

/** Every action a card can start (specs 011 to 017). */
export const ACTION_IDS = [
  'mp4',
  'webm',
  'mov',
  'mkv',
  'gif',
  'webp',
  'png',
  'jpg',
  'speed-2x',
  'speed-0.5x',
  'mute',
  'crop-1x1',
  'crop-9x16',
  'crop-16x9',
  'join-gif',
  'join-webp',
  'join-mp4',
] as const;
export type ActionId = (typeof ACTION_IDS)[number];

/** The name of an action in the language: cards, headings, announcements. */
export function actionName(language: Language, action: ActionId): string {
  return translate(language, `action.${action}` as TextKey);
}

/** A join asks for the name of its result before it starts (S017-R2). */
export const isJoin = (action: ActionId): boolean => action.startsWith('join-');

export type JobState = 'waiting' | 'running' | 'done' | 'failed' | 'cancelled';
export const ENDED_STATES: readonly JobState[] = ['done', 'failed', 'cancelled'];

/** One action card (S010-R16, R20). */
export type Card = {
  action: ActionId;
  applies: number;
  usable: number;
  /** The reason code when the engine that converts is unavailable (R20). */
  unavailable?: string;
  /** On the join cards: the first image's name without extension (S017-R2). */
  suggestedName?: string;
};

export type NoCard = 'cannot-read' | 'not-usable' | 'no-action';
export type WithoutCard = { path: string; name: string; reason: NoCard };

/** The waiting files (R6 to R18). */
export type Waiting = {
  revision: number;
  read: number;
  total: number;
  reading: boolean;
  noFileFound: boolean;
  /** The reason code when files cannot be read now (R14). */
  readingUnavailable?: string;
  cards: Card[];
  withoutCard: WithoutCard[];
};

/** One job of a batch (R26 to R31). */
export type Slot = {
  batch: number;
  slot: number;
  job: number;
  source: string;
  name: string;
  folder: string;
  state: JobState;
  progress?: number;
  working: boolean;
  result?: string;
  resultName?: string;
  failure?: string;
};

export type Summary = { batch: number; done: number; failed: number; cancelled: number };

export type Batch = {
  id: number;
  action: ActionId;
  ended: number;
  total: number;
  slots: Slot[];
  summary?: Summary;
};

export type Question = { batch: number; folder: string };

export type Notice =
  | { drag: 'enter' | 'leave' | 'drop' }
  | { waiting: Waiting }
  | { batchAdded: Batch }
  | { jobs: Slot[] }
  | { batchEnded: Summary }
  | { question: Question }
  | { questionClosed: { batch: number } };

export type Snapshot = { waiting: Waiting; batches: Batch[]; question: Question | null };

/** What a command that was refused answers (R19 to R21, R30). */
export type Refusal = { code: string; text?: string };

export type CancelTarget = { job: number } | { batch: number } | 'all';

export const NO_WAITING: Waiting = {
  revision: 0,
  read: 0,
  total: 0,
  reading: false,
  noFileFound: false,
  cards: [],
  withoutCard: [],
};
