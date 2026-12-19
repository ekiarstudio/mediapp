// What the page knows of Quick Drop (spec 010). The core owns the files, the
// queue and the system; it sends its whole state when the page starts
// watching, then notices on one channel (plan 010, "Notices"). This module
// keeps them, sends the user's choices back, and makes the announcements
// for screen readers (S010-R36).
import { Channel, invoke } from '@tauri-apps/api/core';
import { fill, plural, translate, type Language, type TextKey } from '../i18n/index.ts';
import {
  ENDED_STATES,
  NO_WAITING,
  type Batch,
  type Card,
  type CancelTarget,
  type ActionId,
  type Notice,
  type Question,
  type Refusal,
  type Slot,
  type Snapshot,
  type Summary,
  type Waiting,
  actionName,
  batchName,
  isJoin,
} from './types.ts';
import type { DropPlace, ToolFiles } from '../tools/types.ts';
import { en } from '../i18n/en.ts';
import { reasonText } from '../tools/steps.ts';

/** Failures within this many milliseconds of the first are said together. */
export const FAILURE_WINDOW_MS = 1000;

/** One thing said to screen readers; the serial is never reused. */
export type Announcement = { text: string; serial: number };

type Options = {
  language: () => Language;
  /** True while a question of the app is open: drags are then ignored (R5). */
  blocked: () => boolean;
  /** Called when files are dropped, so the screen can be shown (R3). */
  ondrop: () => void;
  /** A tool's files, as the core sends them (S018-R5). */
  onfiles?: (files: ToolFiles) => void;
  /** What is at a place of the window, in its pixels (S018-R6, R33). */
  placeAt?: (x: number, y: number) => DropPlace;
  /** True while Quick Drop is the screen; without it, always. */
  onScreen?: () => boolean;
};

/** The code of what a command refused, or "refused" when it says nothing. */
export function refusalCode(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string') {
    return error.code;
  }
  return 'refused';
}

export class QuickDropState {
  /** A drag of files is over the window (R3). */
  dragging = $state(false);
  /** The tile a drag is over (S018-R33). */
  overTile = $state<string | null>(null);
  waiting = $state.raw<Waiting>(NO_WAITING);
  batches = $state<Batch[]>([]);
  question = $state.raw<Question | null>(null);
  /** The code of the last refused pick, or of an unavailable card clicked. */
  refusal = $state<string | null>(null);
  /** What went wrong when a result was opened or shown, by job (R30). */
  jobErrors = $state<Record<number, 'notFound' | 'openFailed'>>({});
  /** The join card whose name is being asked (S017-R2); null when no form is open. */
  naming = $state.raw<Card | null>(null);
  /** The batch the keyboard focus goes to once it is on screen (R37). */
  focusBatch = $state<number | null>(null);
  /**
   * What the live regions say (R36). The serial grows with every
   * announcement, so a text said twice in a row is still a change the
   * regions show.
   */
  announcement = $state.raw<Announcement>({ text: '', serial: 0 });

  readonly #options: Options;
  #pending: Notice[] | null = null;
  #failures: Slot[] = [];
  #failureTimer: ReturnType<typeof setTimeout> | null = null;
  /** Said while a question of the app was open, said again when it closes. */
  #held: string[] = [];
  #starting = false;

  constructor(options: Options) {
    this.#options = options;
  }

  /** Starts watching; the core answers its whole state (N3, R33). */
  async watch(): Promise<void> {
    // Notices that arrive before the state does are kept and applied after.
    this.#pending = [];
    const channel = new Channel<Notice>((notice) => {
      if (this.#pending) this.#pending.push(notice);
      else this.apply(notice);
    });
    try {
      this.restore(await invoke<Snapshot>('quick_drop_watch', { channel }));
    } catch (error) {
      console.error('The core did not accept the Quick Drop channel.', error);
    }
    const early = this.#pending;
    this.#pending = null;
    for (const notice of early) this.apply(notice);
  }

  restore(snapshot: Snapshot): void {
    this.waiting = snapshot.waiting;
    for (const files of snapshot.tools ?? []) this.#options.onfiles?.(files);
    this.batches = snapshot.batches;
    this.question = snapshot.question;
  }

  apply(notice: Notice): void {
    if ('drag' in notice) this.#drag(notice.drag);
    else if ('waiting' in notice) this.#setWaiting(notice.waiting);
    else if ('files' in notice) this.#options.onfiles?.(notice.files);
    else if ('dragAt' in notice) this.#over(notice.dragAt);
    else if ('dropped' in notice) void this.#dropped(notice.dropped);
    else if ('batchAdded' in notice) this.#addBatch(notice.batchAdded);
    else if ('jobs' in notice) for (const slot of notice.jobs) this.#setSlot(slot);
    else if ('batchEnded' in notice) this.#endBatch(notice.batchEnded);
    else if ('question' in notice) this.question = notice.question;
    else if (this.question?.batch === notice.questionClosed.batch) this.question = null;
  }

  /** Ends the timers; the page is going away. */
  destroy(): void {
    if (this.#failureTimer) clearTimeout(this.#failureTimer);
    this.#failureTimer = null;
  }

  // ---- What the core says ---------------------------------------------

  #over({ x, y }: { x: number; y: number }): void {
    const place = this.dragging ? this.#options.placeAt?.(x, y) : undefined;
    this.overTile = typeof place === 'object' && 'recipe' in place ? place.recipe : null;
  }

  /** Files were dropped: the page says what is there (S018-R6, R33). */
  async #dropped({ number, x, y }: { number: number; x: number; y: number }): Promise<void> {
    const place = this.#options.placeAt?.(x, y) ?? 'quickDrop';
    try {
      await invoke<boolean>('drop_take', { number, place });
    } catch (error) {
      // The recipe cannot run; the files wait on Quick Drop.
      this.refusal = refusalCode(error);
    }
  }

  #drag(kind: 'enter' | 'leave' | 'drop'): void {
    this.overTile = null;
    if (kind === 'enter') {
      // The core does not send it while a question is open; this is the
      // defence in depth of S010-R5.
      if (!this.#options.blocked()) this.dragging = true;
    } else if (kind === 'leave') {
      this.dragging = false;
    } else {
      // A drop while a question is open is refused and the screen stays as
      // it was (R5).
      const blocked = this.#options.blocked();
      this.dragging = false;
      if (!blocked) this.#options.ondrop();
    }
  }

  #setWaiting(next: Waiting): void {
    const was = this.waiting.reading;
    const changed = next.revision !== this.waiting.revision;
    this.waiting = next;
    // The files changed, so a refusal about the old ones is no longer true.
    if (changed) {
      this.refusal = null;
      // The form was about files that are no longer the waiting ones (S017-R3).
      this.naming = null;
    }
    // Reading ends: after a notice that said it was reading, or when the
    // first notice already says it is not (a folder that cannot be listed).
    if (next.reading || !(was || changed) || !(next.total > 0 || next.noFileFound)) return;
    const language = this.#options.language();
    if (next.total === 0) {
      this.#say(translate(language, 'quickDrop.noFileFound'));
      return;
    }
    const files = plural(language, 'quickDrop.filesRead', next.read);
    const actions = plural(language, 'quickDrop.actionsCount', next.cards.length);
    this.#say(fill(language, 'announce.readingEnded', { files, actions }));
  }

  #addBatch(batch: Batch): void {
    const known = this.batches.findIndex((candidate) => candidate.id === batch.id);
    if (known >= 0) this.batches[known] = batch;
    else this.batches.push(batch);
    // Files chosen for a tile take a moment to be read: the focus is not
    // taken from another screen.
    if (batch.picked && (this.#options.onScreen?.() ?? true)) this.focusBatch = batch.id;
    for (const slot of batch.slots) if (slot.state === 'failed') this.#failed(slot);
    // Nothing ran: there is no end to announce later (S018-R33).
    if (batch.stopped) {
      const language = this.#options.language();
      this.#say(
        fill(language, 'announce.batchEnded', {
          action: batchName(language, batch),
          summary: reasonText(language, batch.stopped, en),
        }),
      );
    }
  }

  #setSlot(slot: Slot): void {
    const batch = this.batches.find((candidate) => candidate.id === slot.batch);
    if (!batch) return;
    const before = batch.slots[slot.slot];
    batch.slots[slot.slot] = slot;
    if (slot.state === 'failed' && before?.state !== 'failed') this.#failed(slot);
  }

  #endBatch(summary: Summary): void {
    const batch = this.batches.find((candidate) => candidate.id === summary.batch);
    if (!batch) return;
    batch.summary = summary;
    const language = this.#options.language();
    this.#say(
      fill(language, 'announce.batchEnded', {
        action: batchName(language, batch),
        summary: this.summaryText(summary),
      }),
    );
  }

  /** Failures in the same second are said together (R36). */
  #failed(slot: Slot): void {
    this.#failures.push(slot);
    this.#failureTimer ??= setTimeout(() => {
      this.#failureTimer = null;
      const failed = this.#failures.splice(0);
      const language = this.#options.language();
      this.#say(
        failed.length === 1
          ? fill(language, 'announce.jobFailed', {
              name: failed[0].name,
              reason: this.failureText(failed[0].failure),
            })
          : fill(language, 'announce.jobsFailed', { count: failed.length }),
      );
    }, FAILURE_WINDOW_MS);
  }

  /** Says a text; while a question is open it is also kept for its close. */
  say(text: string): void {
    this.#say(text);
  }

  #say(text: string): void {
    if (this.#options.blocked()) this.#held.push(text);
    this.announcement = { text, serial: this.announcement.serial + 1 };
  }

  /**
   * A question of the app closed: what was said while it was open is said
   * again, in one announcement, in case the page behind it did not speak.
   */
  dialogClosed(): void {
    const held = this.#held.splice(0);
    if (held.length > 0) this.announcement = { text: held.join(' '), serial: this.announcement.serial + 1 };
  }

  // ---- Texts the screen and the announcements share --------------------

  summaryText(summary: Pick<Summary, 'done' | 'failed' | 'cancelled'>): string {
    return fill(this.#options.language(), 'quickDrop.summary', summary);
  }

  failureText(code: string | undefined): string {
    return translate(this.#options.language(), `failure.reason.${code ?? 'other'}` as TextKey);
  }

  // ---- What the user asks ----------------------------------------------

  async choose(): Promise<void> {
    await this.#call('quick_drop_choose');
  }

  async stopReading(): Promise<void> {
    await this.#call('quick_drop_stop_reading');
  }

  async clearWaiting(): Promise<void> {
    this.refusal = null;
    await this.#call('quick_drop_clear_waiting');
  }

  /**
   * A card was clicked. A join card opens the question for the name of its
   * result and starts nothing (S017-R2); any other starts its batch.
   */
  async choice(card: Card): Promise<void> {
    if (card.unavailable) {
      await this.pick(card);
    } else if (isJoin(card.action)) {
      this.refusal = null;
      this.naming = card;
    } else {
      this.naming = null;
      await this.pick(card);
    }
  }

  /** Leaves the name question without starting anything (S017-R3). */
  cancelNaming(): void {
    this.naming = null;
  }

  /**
   * Starts a card's action as one batch (R19); the refusal is kept (R21).
   * The name is null except for joins (S017-R2).
   */
  async pick(card: Card, name: string | null = null): Promise<void> {
    // An unavailable card only says why (R20).
    if (card.unavailable) {
      this.refusal = card.unavailable;
      return;
    }
    // Enter twice does not start twice.
    if (this.#starting) return;
    this.#starting = true;
    try {
      const batch = await invoke<number>('quick_drop_pick', {
        action: card.action,
        revision: this.waiting.revision,
        name,
      });
      this.naming = null;
      this.refusal = null;
      this.focusBatch = batch;
    } catch (error) {
      const refusal = error as Partial<Refusal>;
      if (refusal?.text) console.error('The queue refused the action:', refusal.text);
      this.refusal = refusalCode(error);
      // On a refusal the form closes; the refusal shows as for any card.
      this.naming = null;
    } finally {
      this.#starting = false;
    }
  }

  /** A tile was picked with the mouse or the keyboard (S018-R34). */
  async runRecipe(id: string): Promise<void> {
    if (this.#starting) return;
    this.#starting = true;
    this.naming = null;
    this.refusal = null;
    try {
      await invoke('recipe_run', { id, revision: this.waiting.revision });
    } catch (error) {
      this.refusal = refusalCode(error);
    } finally {
      this.#starting = false;
    }
  }

  async cancel(target: CancelTarget): Promise<void> {
    await this.#call('quick_drop_cancel', { target });
  }

  async retry(job: number): Promise<void> {
    // The answer is not applied: the core marks the slot and sends it on the
    // channel, and an answer that arrives after a newer notice would undo it
    // (R31).
    try {
      await invoke<Slot | null>('quick_drop_retry', { job });
    } catch (error) {
      console.error('The core did not retry the job.', error);
    }
  }

  async open(job: number): Promise<void> {
    await this.#hand('quick_drop_open', job);
  }

  async show(job: number): Promise<void> {
    await this.#hand('quick_drop_show', job);
  }

  async clearEnded(): Promise<void> {
    try {
      const gone = new Set(await invoke<number[]>('quick_drop_clear_ended'));
      this.batches = this.batches.filter((batch) => !gone.has(batch.id));
    } catch (error) {
      console.error('The core did not clear the ended batches.', error);
    }
  }

  async destinationChoose(batch: number): Promise<void> {
    await this.#call('destination_choose', { batch });
  }

  async destinationDecline(batch: number): Promise<void> {
    await this.#call('destination_decline', { batch });
  }

  /** The number of jobs of a batch that have ended (R27). */
  ended(batch: Batch): number {
    return batch.slots.filter((slot) => ENDED_STATES.includes(slot.state)).length;
  }

  async #hand(command: string, job: number): Promise<void> {
    try {
      await invoke(command, { job });
      delete this.jobErrors[job];
    } catch (error) {
      this.jobErrors[job] = refusalCode(error) === 'notFound' ? 'notFound' : 'openFailed';
    }
  }

  async #call(command: string, args?: Record<string, unknown>): Promise<void> {
    try {
      await invoke(command, args);
    } catch (error) {
      console.error(`The core did not accept ${command}.`, error);
    }
  }

  /** Action names as cards show them. */
  actionName(action: ActionId): string {
    return actionName(this.#options.language(), action);
  }
}
