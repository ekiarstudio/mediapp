// What the core tells the interface about Quick Drop (spec 010), as it
// sends it: codes, never English text, so the language of the moment is used
// when a text is shown (S003-R21).

export const FORMAT_IDS = ['mp4', 'webm', 'mov', 'mkv', 'gif', 'webp', 'png', 'jpg'] as const;
export type FormatId = (typeof FORMAT_IDS)[number];

export type JobState = 'waiting' | 'running' | 'done' | 'failed' | 'cancelled';
export const ENDED_STATES: readonly JobState[] = ['done', 'failed', 'cancelled'];

/** One "Convert to" card (S010-R16, R20). */
export type Card = {
  format: FormatId;
  applies: number;
  usable: number;
  /** The reason code when the engine that converts is unavailable (R20). */
  unavailable?: string;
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
  format: FormatId;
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
