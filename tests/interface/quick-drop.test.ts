// Quick Drop of spec 010 in the interface, with the core imitated: the page
// starts from the core's snapshot, gets notices on one channel, and sends
// the user's choices back as commands. Every test that shows a text runs in
// English and in Spanish.
import { cleanup, render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import App from '../../src/App.svelte';
import { en } from '../../src/i18n/en.ts';
import { es } from '../../src/i18n/es.ts';
import { fill, formatPercent, plural, type Language } from '../../src/i18n/index.ts';
import { slotsNeedingFolder } from '../../src/quickdrop/names.ts';
import { NO_WAITING, actionName, type Batch, type Card, type Slot, type Waiting } from '../../src/quickdrop/types.ts';
import {
  mockCore,
  mockSystemLanguages,
  mockSystemMode,
  sendClose,
  sendQuickDrop,
  stubDialogs,
  type Call,
  type CoreOptions,
} from './core.ts';

const root = document.documentElement;
const LANGUAGES: [Language, typeof en][] = [
  ['en', en],
  ['es', es],
];

beforeEach(() => {
  mockSystemMode(false);
  mockSystemLanguages(['en-US']);
  stubDialogs();
});

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  root.removeAttribute('style');
  root.removeAttribute('lang');
  delete root.dataset.look;
});

// ---- Helpers -------------------------------------------------------------

const waiting = (over: Partial<Waiting> = {}): Waiting => ({ ...NO_WAITING, revision: 7, ...over });
const card = (action: Card['action'], applies = 1, usable = applies, extra: Partial<Card> = {}): Card => ({
  action,
  applies,
  usable,
  ...extra,
});
const slot = (over: Partial<Slot> = {}): Slot => ({
  batch: 1,
  slot: 0,
  job: 10,
  source: 'C:\\clips\\clip.mp4',
  name: 'clip.mp4',
  folder: 'C:\\clips',
  state: 'waiting',
  working: false,
  ...over,
});
const batch = (over: Partial<Batch> = {}): Batch => {
  const slots = over.slots ?? [slot()];
  return {
    id: 1,
    action: 'webp',
    ended: slots.filter((s) => ['done', 'failed', 'cancelled'].includes(s.state)).length,
    total: slots.length,
    slots,
    ...over,
  };
};

/** Renders the app in a language and waits until it is ready. */
async function start(language: Language, options: CoreOptions = {}) {
  mockSystemLanguages([language === 'es' ? 'es-ES' : 'en-US']);
  const calls = mockCore({ ...options, kept: { language, ...options.kept } });
  render(App);
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  return calls;
}

/** Runs a check once in each language, from a clean page. */
async function eachLanguage(run: (language: Language, text: typeof en) => Promise<void>) {
  for (const [language, text] of LANGUAGES) {
    cleanup();
    clearMocks();
    await run(language, text);
  }
}

const sent = (calls: Call[], cmd: string) => calls.filter((c) => c.cmd === cmd).map((c) => c.payload);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const send = (notice: Parameters<typeof sendQuickDrop>[0]) => {
  sendQuickDrop(notice);
  flushSync();
};
const cardButton = (language: Language, action: Card['action']) =>
  screen.getByRole('button', { name: new RegExp(actionName(language, action)) });
const cardItems = () => screen.getAllByRole('listitem').filter((li) => li.querySelector('.card'));

/** What a screen reader reads for a control. */
function nameOf(element: Element): string {
  const label = element.getAttribute('aria-label');
  if (label) return label;
  const by = element.getAttribute('aria-labelledby');
  if (by) {
    return by
      .split(' ')
      .map((id) => document.getElementById(id)?.textContent ?? '')
      .join(' ')
      .trim();
  }
  return (element.textContent ?? '').replace(/\s+/g, ' ').trim();
}

// ---- T10: the entry and the opening screen --------------------------------

test('s010_r1_quick_drop_entry_in_make', async () => {
  await eachLanguage(async (language, text) => {
    await start(language);
    const nav = screen.getByRole('navigation', { name: text['sidebar.label'] });
    // The groups with an entry show a heading, and Quick Drop is the first
    // entry of Make (spec 018 added Tools and the Library).
    const headings = within(nav).getAllByRole('heading');
    expect(headings.map((h) => h.textContent)).toEqual([text['group.make'], text['group.organize']]);
    const make = headings[0].parentElement!;
    expect(
      within(make)
        .getAllByRole('button')
        .map((b) => b.textContent?.trim()),
    ).toEqual([text['entry.quick-drop'], text['entry.tools']]);
  });
});

test('s010_r1_opens_on_quick_drop', async () => {
  await eachLanguage(async (language, text) => {
    await start(language);
    const entry = screen.getByRole('button', { name: text['entry.quick-drop'] });
    expect(entry.getAttribute('aria-current')).toBe('page');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(text['quickDrop.title']);
    expect(document.activeElement).toBe(entry);
  });
});

test('s010_n3_quick_drop_watched_before_ready', async () => {
  const batches = [batch({ id: 4, slots: [slot({ batch: 4, state: 'running' })] })];
  const calls = await start('en', { snapshot: { batches } });
  const order = calls.map((c) => c.cmd);
  expect(order.indexOf('quick_drop_watch')).toBeGreaterThanOrEqual(0);
  expect(order.indexOf('quick_drop_watch')).toBeLessThan(order.indexOf('app_ready'));
  // The core's answer is on screen when the window is told it can show.
  expect(screen.getByRole('region', { name: 'Convert to WebP · 0 of 1 ended' })).toBeTruthy();
});

// ---- T11: the screen -------------------------------------------------------

test('s010_r2_whole_screen_is_the_drop_place_with_text_and_button', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language);
    const area = document.querySelector<HTMLElement>('[data-drop-area]')!;
    // The drop area is the screen itself: it holds the title, the text, the
    // button and everything else the screen shows.
    expect(screen.getByRole('region', { name: text['quickDrop.title'] })).toBe(area);
    expect(within(area).getByText(text['quickDrop.dropText'])).toBeTruthy();
    await userEvent.setup().click(button(text['quickDrop.choose']));
    expect(sent(calls, 'quick_drop_choose')).toHaveLength(1);
  });
});

test('s010_r12_counter_and_stop_shown', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ reading: true, read: 2, total: 5, cards: [card('png')] }) },
    });
    expect(screen.getByText(plural(language, 'quickDrop.reading', 5, { read: 2 }))).toBeTruthy();
    // Cards come only when every file is read (R16).
    expect(screen.queryByRole('heading', { name: text['quickDrop.actions'] })).toBeNull();
    // The counter rises, and one file has its own form.
    send({ waiting: waiting({ reading: true, read: 3, total: 5 }) });
    expect(screen.getByText(plural(language, 'quickDrop.reading', 5, { read: 3 }))).toBeTruthy();
    await userEvent.setup().click(button(text['quickDrop.stop']));
    expect(sent(calls, 'quick_drop_stop_reading')).toHaveLength(1);
    send({ waiting: waiting({ reading: true, read: 0, total: 1 }) });
    expect(screen.getByText(plural(language, 'quickDrop.reading', 1, { read: 0 }))).toBeTruthy();
    // Numbers are written the way the language does.
    send({ waiting: waiting({ reading: true, read: 1200, total: 12000 }) });
    expect(screen.getByText(plural(language, 'quickDrop.reading', 12000, { read: 1200 }))).toBeTruthy();
    expect(screen.getByText(/12[.,\u00a0]000/)).toBeTruthy();
  });
});

test('s010_r14_reason_in_place_of_cards', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, {
      snapshot: { waiting: waiting({ total: 2, readingUnavailable: 'missing', cards: [card('png')] }) },
    });
    expect(
      screen.getByText(fill(language, 'quickDrop.unreadable', { reason: text['unavailable.missing'] })),
    ).toBeTruthy();
    // No card, and no "not usable" for files that were never read.
    expect(screen.queryByRole('heading', { name: text['quickDrop.actions'] })).toBeNull();
    expect(screen.queryByRole('heading', { name: text['quickDrop.withoutCard'] })).toBeNull();
    // A code the page does not know still gives a reason.
    send({ waiting: waiting({ total: 2, readingUnavailable: 'something-new' }) });
    expect(
      screen.getByText(fill(language, 'quickDrop.unreadable', { reason: text['unavailable.other'] })),
    ).toBeTruthy();
  });
});

test('s010_r15_clear_is_always_there', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language);
    const user = userEvent.setup();
    expect(screen.queryByRole('button', { name: text['quickDrop.clear'] })).toBeNull();
    const states: Partial<Waiting>[] = [
      { reading: true, read: 1, total: 4 },
      { total: 2, cards: [card('png')] },
      { total: 1, withoutCard: [{ path: 'C:\\a\\b.txt', name: 'b.txt', reason: 'not-usable' }] },
    ];
    for (const state of states) {
      send({ waiting: waiting(state) });
      await user.click(button(text['quickDrop.clear']));
    }
    expect(sent(calls, 'quick_drop_clear_waiting')).toHaveLength(states.length);
  });
});

test('s010_r16_card_says_how_many', async () => {
  await eachLanguage(async (language) => {
    await start(language, {
      snapshot: { waiting: waiting({ total: 5, cards: [card('mp4', 3, 5), card('png', 5, 5)] }) },
    });
    const cards = cardItems();
    expect(cards.map((li) => li.querySelector('.card-name')?.textContent)).toEqual([
      actionName(language, 'mp4'),
      actionName(language, 'png'),
    ]);
    // Only a card that does not apply to every usable file says how many.
    expect(within(cards[0]).getByText(fill(language, 'quickDrop.cardCount', { applies: 3, usable: 5 }))).toBeTruthy();
    expect(cards[1].querySelector('.card-count')).toBeNull();
  });
});

test('s010_r18_list_with_reasons', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, {
      snapshot: {
        waiting: waiting({
          total: 4,
          cards: [card('png')],
          withoutCard: [
            { path: 'C:\\a\\broken.bin', name: 'broken.bin', reason: 'cannot-read' },
            { path: 'C:\\a\\notes.txt', name: 'notes.txt', reason: 'not-usable' },
            { path: 'C:\\a\\own.png', name: 'own.png', reason: 'no-action' },
          ],
        }),
      },
    });
    const list = screen.getByRole('region', { name: text['quickDrop.withoutCard'] });
    expect(within(list).getAllByRole('listitem').map(nameOf)).toEqual([
      `broken.bin ${text['quickDrop.withoutCard.cannot-read']}`,
      `notes.txt ${text['quickDrop.withoutCard.not-usable']}`,
      `own.png ${text['quickDrop.withoutCard.no-action']}`,
    ]);
  });
});

test('s010_r19_card_click_picks', async () => {
  await eachLanguage(async (language, text) => {
    const answers: NonNullable<CoreOptions['answers']> = {
      quick_drop_pick: () => {
        throw { code: 'changed' };
      },
    };
    const calls = await start(language, {
      answers,
      snapshot: { waiting: waiting({ revision: 9, total: 2, cards: [card('webp', 2), card('jpg', 1, 2)] }) },
    });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'webp'));
    // The pick sends the cards' revision.
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'webp', revision: 9, name: null }]);
    // A refusal because the files changed keeps the cards the page has and
    // says so; the core's next notice brings the new ones.
    expect(screen.getByRole('alert').textContent).toBe(text['quickDrop.refusal.changed']);
    expect(cardItems()).toHaveLength(2);
    // Files still being read: the same.
    answers.quick_drop_pick = () => {
      throw { code: 'reading' };
    };
    await user.click(cardButton(language, 'webp'));
    expect(screen.getByRole('alert').textContent).toBe(text['quickDrop.refusal.reading']);
    expect(cardItems()).toHaveLength(2);
  });
});

test('s010_r20_unavailable_card_reachable_with_reason', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ total: 1, cards: [card('png', 1, 1, { unavailable: 'other-version' })] }) },
    });
    const user = userEvent.setup();
    const png = cardButton(language, 'png');
    // Not `disabled`: it stays in the tab order and its reason is read.
    expect(png.hasAttribute('disabled')).toBe(false);
    expect(png.getAttribute('aria-disabled')).toBe('true');
    const reason = fill(language, 'quickDrop.cardUnavailable', { reason: text['unavailable.other-version'] });
    expect(document.getElementById(png.getAttribute('aria-describedby')!)!.textContent?.trim()).toBe(reason);
    // The entries, the drop button and Clear come first.
    for (let i = 0; i < 6; i++) await user.tab();
    expect(document.activeElement).toBe(png);
    await user.click(png);
    // A click only says why; nothing is started.
    expect(sent(calls, 'quick_drop_pick')).toEqual([]);
    expect(screen.getByRole('alert').textContent).toBe(reason);
  });
});

test('s010_r21_refusal_shown', async () => {
  await eachLanguage(async (language, text) => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
    const answers: NonNullable<CoreOptions['answers']> = {
      quick_drop_pick: () => {
        throw { code: 'refused', text: 'the queue is full' };
      },
    };
    await start(language, { answers, snapshot: { waiting: waiting({ total: 1, cards: [card('png')] }) } });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'png'));
    // The reason is in the language of the moment, never the queue's
    // English text, and the cards stay (R21).
    expect(screen.getByRole('alert').textContent).toBe(text['quickDrop.refusal.refused']);
    expect(screen.queryByText('the queue is full')).toBeNull();
    expect(cardItems()).toHaveLength(1);
    // An engine that is not available names its reason.
    answers.quick_drop_pick = () => {
      throw { code: 'missing' };
    };
    await user.click(cardButton(language, 'png'));
    expect(screen.getByRole('alert').textContent).toBe(
      fill(language, 'quickDrop.cardUnavailable', { reason: text['unavailable.missing'] }),
    );
    errors.mockRestore();
  });
});

// ---- T12: drag over the window ---------------------------------------------

/** Starts on Settings with a radio button focused, as a person leaves it. */
async function startOnSettings(options: CoreOptions = {}) {
  const calls = await start('en', options);
  await userEvent.setup().click(screen.getByRole('button', { name: 'Settings' }));
  const radio = screen.getByRole('radio', { name: 'Dark' });
  radio.focus();
  return { calls, radio };
}

test('s010_r3_drag_brings_quick_drop_and_keeps_focus', async () => {
  const { radio } = await startOnSettings();
  expect(screen.queryByRole('region', { name: 'Quick Drop' })).toBeNull();
  send({ drag: 'enter' });
  // Quick Drop is shown, its entry is the current one and the screen is
  // ready to take the files; the focus has not moved.
  expect(screen.getByRole('region', { name: 'Quick Drop' }).getAttribute('data-ready')).toBe('true');
  expect(screen.getByRole('button', { name: 'Quick Drop' }).getAttribute('aria-current')).toBe('page');
  expect(screen.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBeNull();
  expect(document.activeElement).toBe(radio);
  // Settings stays under it, so the control keeps its focus.
  expect(radio.isConnected).toBe(true);
  // The drop makes Quick Drop the screen; the focus was in the screen that
  // closes, so it goes to the entry, as choosing the entry would leave it.
  send({ drag: 'drop' });
  expect(screen.queryByRole('region', { name: 'Settings' })).toBeNull();
  expect(screen.getAllByRole('region', { name: 'Quick Drop' })).toHaveLength(1);
  expect(screen.getByRole('region', { name: 'Quick Drop' }).hasAttribute('data-ready')).toBe(false);
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Quick Drop' })));
});

test('s010_r3_drag_over_quick_drop_only_marks_it_ready', async () => {
  await start('en');
  const entry = screen.getByRole('button', { name: 'Quick Drop' });
  send({ drag: 'enter' });
  expect(screen.getAllByRole('region', { name: 'Quick Drop' })).toHaveLength(1);
  expect(document.querySelector('[data-drop-area]')!.getAttribute('data-ready')).toBe('true');
  expect(document.activeElement).toBe(entry);
});

test('s010_r4_leave_without_drop_restores_screen', async () => {
  const { radio } = await startOnSettings();
  send({ drag: 'enter' });
  expect(screen.getByRole('region', { name: 'Quick Drop' })).toBeTruthy();
  send({ drag: 'leave' });
  expect(screen.queryByRole('region', { name: 'Quick Drop' })).toBeNull();
  expect(screen.getByRole('region', { name: 'Settings' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBe('page');
  expect(screen.getByRole('button', { name: 'Quick Drop' }).getAttribute('aria-current')).toBeNull();
  expect(document.activeElement).toBe(radio);
});

test('s010_r5_drag_ignored_while_a_dialog_is_open', async () => {
  const { radio } = await startOnSettings();
  // The close question is open: a drag changes nothing.
  sendClose({ open: 1 });
  flushSync();
  send({ drag: 'enter' });
  expect(screen.queryByRole('region', { name: 'Quick Drop' })).toBeNull();
  send({ drag: 'drop' });
  expect(screen.getByRole('region', { name: 'Settings' })).toBeTruthy();
  sendClose({ count: 0 });
  flushSync();
  // The destination question is open: the same.
  send({ question: { batch: 3, folder: 'C:\\locked' } });
  send({ drag: 'enter' });
  expect(screen.queryByRole('region', { name: 'Quick Drop' })).toBeNull();
  send({ drag: 'drop' });
  expect(screen.getByRole('region', { name: 'Settings' })).toBeTruthy();
  expect(radio.isConnected).toBe(true);
});

test('s010_r5_drop_that_arrives_after_a_question_opened_is_refused', async () => {
  const { radio } = await startOnSettings();
  send({ drag: 'enter' });
  sendClose({ open: 2 });
  flushSync();
  send({ drag: 'drop' });
  // The screen is as it was before the drag.
  expect(screen.getByRole('region', { name: 'Settings' })).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Quick Drop' })).toBeNull();
  expect(radio.isConnected).toBe(true);
});

// ---- T13: the batch list ---------------------------------------------------

test('s010_r26_folder_shown_when_names_clash', async () => {
  // The rule, apart from any screen.
  const named = [
    { slot: 0, name: 'clip.mp4' },
    { slot: 1, name: 'other.mp4' },
    { slot: 2, name: 'clip.mp4' },
  ];
  expect([...slotsNeedingFolder(named)]).toEqual([0, 2]);
  expect(slotsNeedingFolder([{ slot: 0, name: 'a' }]).size).toBe(0);
  // On the screen: the folder only for the two that share a name.
  const slots = [
    slot({ slot: 0, job: 10, source: 'C:\\a\\clip.mp4', folder: 'C:\\a' }),
    slot({ slot: 1, job: 11, source: 'C:\\b\\clip.mp4', folder: 'C:\\b' }),
    slot({ slot: 2, job: 12, source: 'C:\\a\\solo.mp4', name: 'solo.mp4', folder: 'C:\\a' }),
  ];
  await start('en', { snapshot: { batches: [batch({ slots })] } });
  const jobs = [...document.querySelectorAll('.job')];
  expect(jobs.map((job) => job.querySelector('.folder')?.textContent ?? null)).toEqual(['C:\\a', 'C:\\b', null]);
});

test('s010_r26_job_shows_state_and_progress', async () => {
  await eachLanguage(async (language, text) => {
    const slots = [
      slot({ slot: 0, job: 10, state: 'running', progress: 40 }),
      slot({ slot: 1, job: 11, name: 'b.mp4', state: 'running', working: true }),
      slot({ slot: 2, job: 12, name: 'c.mp4', state: 'waiting' }),
    ];
    await start(language, { snapshot: { batches: [batch({ slots })] } });
    const [first, second, third] = [...document.querySelectorAll<HTMLElement>('.job')];
    expect(within(first).getByText(text['quickDrop.state.running'])).toBeTruthy();
    expect(within(first).getByRole('progressbar').getAttribute('value')).toBe('40');
    expect(first.querySelector('.detail')!.textContent).toBe(formatPercent(language, 0.4));
    // A length that is not known shows "Working" and a bar with no value.
    expect(within(second).getByText(text['quickDrop.working'])).toBeTruthy();
    expect(within(second).getByRole('progressbar').hasAttribute('value')).toBe(false);
    expect(within(third).getByText(text['quickDrop.state.waiting'])).toBeTruthy();
    // Notices move it.
    send({ jobs: [slot({ slot: 0, job: 10, state: 'running', progress: 75 })] });
    expect(within(first).getByRole('progressbar').getAttribute('value')).toBe('75');
    send({ jobs: [slot({ slot: 2, job: 12, name: 'c.mp4', state: 'running', progress: 5 })] });
    expect(within(third).getByText(text['quickDrop.state.running'])).toBeTruthy();
  });
});

test('s010_r27_ended_of_total', async () => {
  await eachLanguage(async (language) => {
    const slots = [
      slot({ slot: 0, job: 10, state: 'done', resultName: 'clip.webp' }),
      slot({ slot: 1, job: 11, name: 'b.mp4', state: 'running', progress: 10 }),
      slot({ slot: 2, job: 12, name: 'c.mp4', state: 'waiting' }),
    ];
    await start(language, { snapshot: { batches: [batch({ slots })] } });
    const heading = (ended: number) =>
      fill(language, 'quickDrop.batch', { action: actionName(language, 'webp'), ended, total: 3 });
    expect(nameOf(screen.getByRole('heading', { level: 3 }))).toBe(heading(1));
    send({ jobs: [slot({ slot: 1, job: 11, name: 'b.mp4', state: 'failed', failure: 'other' })] });
    expect(nameOf(screen.getByRole('heading', { level: 3 }))).toBe(heading(2));
  });
});

test('s010_r28_cancel_job_batch_and_everything', async () => {
  await eachLanguage(async (language, text) => {
    const slots = [
      slot({ slot: 0, job: 10, state: 'running', progress: 10 }),
      slot({ slot: 1, job: 11, name: 'b.mp4', state: 'waiting' }),
    ];
    const calls = await start(language, { snapshot: { batches: [batch({ id: 6, slots })] } });
    const user = userEvent.setup();
    await user.click(button(fill(language, 'quickDrop.cancelNamed', { name: 'b.mp4' })));
    await user.click(button(fill(language, 'quickDrop.cancelBatchNamed', { action: actionName(language, 'webp') })));
    await user.click(button(text['quickDrop.cancelAll']));
    expect(sent(calls, 'quick_drop_cancel')).toEqual([
      { target: { job: 11 } },
      { target: { batch: 6 } },
      { target: 'all' },
    ]);
  });
});

test('s010_r29_open_and_show_use_the_result', async () => {
  await eachLanguage(async (language) => {
    const slots = [slot({ job: 10, state: 'done', result: 'C:\\clips\\clip.webp', resultName: 'clip.webp' })];
    const calls = await start(language, { snapshot: { batches: [batch({ slots })] } });
    const user = userEvent.setup();
    expect(screen.getByText(fill(language, 'quickDrop.result', { name: 'clip.webp' }))).toBeTruthy();
    await user.click(button(fill(language, 'quickDrop.openNamed', { name: 'clip.mp4' })));
    await user.click(button(fill(language, 'quickDrop.showNamed', { name: 'clip.mp4' })));
    // Only the job's number goes to the core, never a path.
    expect(sent(calls, 'quick_drop_open')).toEqual([{ job: 10 }]);
    expect(sent(calls, 'quick_drop_show')).toEqual([{ job: 10 }]);
  });
});

test('s010_r30_missing_result_is_file_not_found', async () => {
  await eachLanguage(async (language, text) => {
    const answers: NonNullable<CoreOptions['answers']> = {
      quick_drop_open: () => {
        throw { code: 'notFound' };
      },
      quick_drop_show: () => {
        throw { code: 'notFound' };
      },
    };
    const slots = [slot({ job: 10, state: 'done', resultName: 'clip.webp' })];
    await start(language, { answers, snapshot: { batches: [batch({ slots })] } });
    const user = userEvent.setup();
    await user.click(button(fill(language, 'quickDrop.openNamed', { name: 'clip.mp4' })));
    expect(screen.getByText(text['quickDrop.notFound'])).toBeTruthy();
    // A later success clears it.
    answers.quick_drop_open = () => null;
    await user.click(button(fill(language, 'quickDrop.openNamed', { name: 'clip.mp4' })));
    expect(screen.queryByText(text['quickDrop.notFound'])).toBeNull();
    await user.click(button(fill(language, 'quickDrop.showNamed', { name: 'clip.mp4' })));
    expect(screen.getByText(text['quickDrop.notFound'])).toBeTruthy();
  });
});

test('s010_r31_failure_reason_in_language_and_retry', async () => {
  const slots = [
    slot({ slot: 0, job: 10, state: 'failed', failure: 'cannot-write' }),
    slot({ slot: 1, job: 11, name: 'b.mp4', state: 'cancelled' }),
  ];
  const answers: NonNullable<CoreOptions['answers']> = {
    quick_drop_retry: () => slot({ slot: 0, job: 10, state: 'failed', failure: 'cannot-write' }),
  };
  const calls = await start('en', { answers, snapshot: { batches: [batch({ slots })] } });
  const user = userEvent.setup();
  expect(screen.getByText(en['failure.reason.cannot-write'])).toBeTruthy();
  // The reason is made when it is shown: choosing Spanish changes it.
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(screen.getByRole('radio', { name: 'Español' }));
  await user.click(screen.getByRole('button', { name: es['entry.quick-drop'] }));
  expect(screen.getByText(es['failure.reason.cannot-write'])).toBeTruthy();
  expect(screen.queryByText(en['failure.reason.cannot-write'])).toBeNull();
  // Failed and cancelled jobs both offer Retry, named with their file.
  expect(button(fill('es', 'quickDrop.retryNamed', { name: 'b.mp4' }))).toBeTruthy();
  await user.click(button(fill('es', 'quickDrop.retryNamed', { name: 'clip.mp4' })));
  expect(sent(calls, 'quick_drop_retry')).toEqual([{ job: 10 }]);
  // The core sends the new job on the channel; the page does not take it
  // from the answer (S010-R31).
  send({ jobs: [slot({ slot: 0, job: 20, state: 'waiting' })] });
  const retried = document.querySelector<HTMLElement>('[data-job="20"]')!;
  expect(within(retried).getByText(es['quickDrop.state.waiting'])).toBeTruthy();
});

test('s010_r32_summary_counts_retry_in_place', async () => {
  await eachLanguage(async (language) => {
    const slots = [
      slot({ slot: 0, job: 10, state: 'done', resultName: 'clip.webp' }),
      slot({ slot: 1, job: 11, name: 'b.mp4', state: 'failed', failure: 'other' }),
    ];
    await start(language, { snapshot: { batches: [batch({ slots })] } });
    expect(document.querySelector('.summary')).toBeNull();
    send({ batchEnded: { batch: 1, done: 1, failed: 1, cancelled: 0 } });
    expect(document.querySelector('.summary')!.textContent).toBe(
      fill(language, 'quickDrop.summary', { done: 1, failed: 1, cancelled: 0 }),
    );
    // The retry replaces the failed job: while it runs there is no summary.
    send({ jobs: [slot({ slot: 1, job: 21, name: 'b.mp4', state: 'running', progress: 1 })] });
    expect(document.querySelector('.summary')).toBeNull();
    // It ends done: the retried job is counted in place of the old one.
    send({ jobs: [slot({ slot: 1, job: 21, name: 'b.mp4', state: 'done', resultName: 'b.webp' })] });
    send({ batchEnded: { batch: 1, done: 2, failed: 0, cancelled: 0 } });
    expect(document.querySelector('.summary')!.textContent).toBe(
      fill(language, 'quickDrop.summary', { done: 2, failed: 0, cancelled: 0 }),
    );
    expect(document.querySelectorAll('.job')).toHaveLength(2);
  });
});

test('s010_r33_batches_kept_for_the_session', async () => {
  const snapshot = { batches: [batch({ id: 1, slots: [slot({ state: 'done', resultName: 'clip.webp' })] })] };
  const calls = await start('en', { snapshot });
  const user = userEvent.setup();
  expect(document.querySelectorAll('.batch')).toHaveLength(1);
  // Another screen and back: the list is still there.
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(screen.getByRole('button', { name: 'Quick Drop' }));
  expect(document.querySelectorAll('.batch')).toHaveLength(1);
  expect(sent(calls, 'quick_drop_watch')).toHaveLength(1);
  // A reloaded page asks the core and gets the list again.
  cleanup();
  clearMocks();
  const again = await start('en', { snapshot });
  expect(sent(again, 'quick_drop_watch')).toHaveLength(1);
  expect(document.querySelectorAll('.batch')).toHaveLength(1);
});

test('s010_r34_clear_ended_touches_no_file', async () => {
  const batches = [
    batch({ id: 1, slots: [slot({ batch: 1, state: 'done', resultName: 'clip.webp' })] }),
    batch({ id: 2, slots: [slot({ batch: 2, job: 30, name: 'run.mp4', state: 'running', progress: 3 })] }),
  ];
  const answers: NonNullable<CoreOptions['answers']> = { quick_drop_clear_ended: () => [1] };
  const calls = await start('en', { answers, snapshot: { batches } });
  await userEvent.setup().click(button('Clear ended'));
  expect(document.querySelectorAll('.batch')).toHaveLength(1);
  expect(screen.getByText('run.mp4')).toBeTruthy();
  // Nothing was asked of any file.
  expect(calls.map((c) => c.cmd).filter((cmd) => /open|show|cancel|retry|pick/.test(cmd))).toEqual([]);
});

test('s010_r35_more_batches_while_others_run', async () => {
  const running = batch({ id: 1, slots: [slot({ batch: 1, state: 'running', progress: 20 })] });
  await start('en', { snapshot: { batches: [running] } });
  send({
    batchAdded: batch({
      id: 2,
      action: 'png',
      slots: [slot({ batch: 2, job: 40, name: 'pic.jpg', state: 'waiting' })],
    }),
  });
  const sections = [...document.querySelectorAll<HTMLElement>('.batch')];
  expect(sections.map((s) => s.id)).toEqual(['quick-drop-batch-1', 'quick-drop-batch-2']);
  // The first keeps running, and each has its own heading and place.
  expect(within(sections[0]).getByText('Running')).toBeTruthy();
  expect(nameOf(within(sections[1]).getByRole('heading'))).toBe('Convert to PNG · 0 of 1 ended');
});

test('s010_r37_focus_moves_to_new_batch', async () => {
  const answers: NonNullable<CoreOptions['answers']> = { quick_drop_pick: () => 5 };
  await start('en', { answers, snapshot: { waiting: waiting({ total: 1, cards: [card('webp')] }) } });
  await userEvent.setup().click(cardButton('en', 'webp'));
  // The notice that adds the batch comes after the answer.
  send({ batchAdded: batch({ id: 5, slots: [slot({ batch: 5 })] }) });
  await waitFor(() => expect(document.activeElement).toBe(document.getElementById('quick-drop-batch-5')));
  expect(document.activeElement!.getAttribute('aria-labelledby')).toBe('quick-drop-batch-title-5');
});

// ---- T14: the destination question -----------------------------------------

test('s010_r22_question_names_the_folder', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language);
    const opener = button(text['quickDrop.choose']);
    opener.focus();
    send({ question: { batch: 3, folder: 'C:\\Read only' } });
    const dialog = screen.getByRole('dialog', { name: text['destination.title'] });
    expect(dialog.hasAttribute('open')).toBe(true);
    expect(dialog.textContent).toContain(fill(language, 'destination.text', { folder: 'C:\\Read only' }));
    // Focus starts on "Choose a folder…".
    const choose = within(dialog).getByRole('button', { name: text['destination.choose'] });
    expect(document.activeElement).toBe(choose);
    expect(
      within(dialog)
        .getAllByRole('button')
        .map((b) => b.textContent?.trim()),
    ).toEqual([text['destination.decline'], text['destination.choose']]);
    await userEvent.setup().click(choose);
    expect(sent(calls, 'destination_choose')).toEqual([{ batch: 3 }]);
    // The question stays until the core closes it (a cancelled picker adds
    // nothing), and then focus goes back to where it was.
    expect(screen.getByRole('dialog')).toBeTruthy();
    send({ questionClosed: { batch: 3 } });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(opener);
  });
});

test('s010_r24_escape_declines', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, { snapshot: { question: { batch: 3, folder: 'C:\\Read only' } } });
    const user = userEvent.setup();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: text['destination.choose'] }));
    await user.keyboard('{Escape}');
    // The dialog's own cancel can follow the key: one answer in all.
    screen.getByRole('dialog').dispatchEvent(new Event('cancel', { cancelable: true }));
    expect(sent(calls, 'destination_decline')).toEqual([{ batch: 3 }]);
    // The button says the same, for the next question.
    send({ questionClosed: { batch: 3 } });
    send({ question: { batch: 4, folder: 'D:\\Other' } });
    await user.click(screen.getByRole('button', { name: text['destination.decline'] }));
    expect(sent(calls, 'destination_decline')).toEqual([{ batch: 3 }, { batch: 4 }]);
  });
});

test('s010_r25_next_question_after_answer', async () => {
  const calls = await start('en');
  const user = userEvent.setup();
  const opener = button('Choose files');
  opener.focus();
  send({ question: { batch: 3, folder: 'C:\\First' } });
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  // The core asks one at a time: the first closes, then the next opens.
  send({ questionClosed: { batch: 3 } });
  send({ question: { batch: 4, folder: 'D:\\Second' } });
  const dialog = screen.getByRole('dialog');
  expect(dialog.textContent).toContain('D:\\Second');
  expect(dialog.textContent).not.toContain('C:\\First');
  expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Choose a folder…' }));
  await user.click(within(dialog).getByRole('button', { name: 'Choose a folder…' }));
  expect(sent(calls, 'destination_choose')).toEqual([{ batch: 4 }]);
  // A closing notice for a batch that is not the open one changes nothing.
  send({ questionClosed: { batch: 3 } });
  expect(screen.getByRole('dialog')).toBeTruthy();
  send({ questionClosed: { batch: 4 } });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(opener);
});

// ---- T15: announcements and keyboard ---------------------------------------

// The page has two live regions that take turns (a repeated text is still a
// change); what is said is the text of the one that has any.
const regions = (within: ParentNode = document) =>
  [...within.querySelectorAll<HTMLElement>('[data-announcer]')].filter((region) => !region.closest('dialog'));
const status = () =>
  regions()
    .map((region) => region.textContent)
    .join('');

test('s010_r36_announces_without_moving_focus', async () => {
  await eachLanguage(async (language, text) => {
    const slots = [
      slot({ slot: 0, job: 10, state: 'running' }),
      slot({ slot: 1, job: 11, name: 'b.mp4', state: 'running' }),
      slot({ slot: 2, job: 12, name: 'c.mp4', state: 'running' }),
    ];
    await start(language, {
      snapshot: { waiting: waiting({ reading: true, read: 2, total: 3 }), batches: [batch({ slots })] },
    });
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    for (const live of regions()) {
      expect(live.getAttribute('role')).toBe('status');
      expect(live.getAttribute('aria-live')).toBe('polite');
    }
    const focused = document.activeElement;
    // Reading ends.
    send({ waiting: waiting({ reading: false, read: 3, total: 3, cards: [card('png'), card('jpg')] }) });
    expect(status()).toBe(
      fill(language, 'announce.readingEnded', {
        files: plural(language, 'quickDrop.filesRead', 3),
        actions: plural(language, 'quickDrop.actionsCount', 2),
      }),
    );
    // One failure is said with its file and its reason, after a moment.
    send({ jobs: [slot({ slot: 0, job: 10, state: 'failed', failure: 'cannot-write' })] });
    vi.advanceTimersByTime(1100);
    flushSync();
    expect(status()).toBe(
      fill(language, 'announce.jobFailed', { name: 'clip.mp4', reason: text['failure.reason.cannot-write'] }),
    );
    // Failures in the same second are said together.
    send({
      jobs: [
        slot({ slot: 1, job: 11, name: 'b.mp4', state: 'failed', failure: 'other' }),
        slot({ slot: 2, job: 12, name: 'c.mp4', state: 'failed', failure: 'other' }),
      ],
    });
    vi.advanceTimersByTime(1100);
    flushSync();
    expect(status()).toBe(fill(language, 'announce.jobsFailed', { count: 2 }));
    // The batch ends.
    send({ batchEnded: { batch: 1, done: 0, failed: 3, cancelled: 0 } });
    expect(status()).toBe(
      fill(language, 'announce.batchEnded', {
        action: actionName(language, 'webp'),
        summary: fill(language, 'quickDrop.summary', { done: 0, failed: 3, cancelled: 0 }),
      }),
    );
    // None of it moved the keyboard focus.
    expect(document.activeElement).toBe(focused);
    vi.useRealTimers();
  });
});

const FULL: NonNullable<CoreOptions['snapshot']> = {
  waiting: waiting({
    total: 3,
    cards: [card('mp4', 2, 3), card('png', 3, 3, { unavailable: 'missing' })],
    withoutCard: [{ path: 'C:\\a\\notes.txt', name: 'notes.txt', reason: 'not-usable' }],
  }),
  batches: [
    batch({
      slots: [
        slot({ slot: 0, job: 10, state: 'running', progress: 30 }),
        slot({ slot: 1, job: 11, name: 'b.mp4', state: 'done', resultName: 'b.webp' }),
        slot({ slot: 2, job: 12, name: 'c.mp4', state: 'failed', failure: 'cannot-write' }),
      ],
    }),
  ],
};

test('s010_n4_every_control_named_in_both_languages', async () => {
  await eachLanguage(async (language) => {
    await start(language, { snapshot: FULL });
    const controls = [...document.querySelectorAll('button, progress, section[aria-labelledby]')];
    expect(controls.length).toBeGreaterThan(10);
    for (const control of controls) {
      const name = nameOf(control);
      expect(name, control.outerHTML).not.toBe('');
      // No key of the dictionary shows where a text was missing.
      expect(name).not.toMatch(/quickDrop\.|destination\.|announce\.|unavailable\./);
    }
    // Every action of a job names its file, so the actions can be told apart.
    const jobButtons = [...document.querySelectorAll('.job button')].map(nameOf);
    expect(jobButtons).toEqual([
      fill(language, 'quickDrop.cancelNamed', { name: 'clip.mp4' }),
      fill(language, 'quickDrop.openNamed', { name: 'b.mp4' }),
      fill(language, 'quickDrop.showNamed', { name: 'b.mp4' }),
      fill(language, 'quickDrop.retryNamed', { name: 'c.mp4' }),
    ]);
    expect(new Set(jobButtons).size).toBe(jobButtons.length);
  });
});

test('s010_n4_tab_order_follows_layout', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, { snapshot: FULL });
    const user = userEvent.setup();
    // Focus starts on the current entry; Tab then follows the screen from
    // the top: the other entries, the drop button, Clear, the cards, then the
    // batches (Cancel all, Clear ended, the batch, its jobs).
    expect(document.activeElement).toBe(screen.getByRole('button', { name: text['entry.quick-drop'] }));
    const order: string[] = [];
    for (let i = 0; i < 14; i++) {
      await user.tab();
      order.push(nameOf(document.activeElement!));
    }
    expect(order).toEqual([
      text['entry.tools'],
      text['entry.library'],
      text['entry.settings'],
      text['quickDrop.choose'],
      text['quickDrop.clear'],
      expect.stringContaining(actionName(language, 'mp4')),
      expect.stringContaining(actionName(language, 'png')),
      text['quickDrop.cancelAll'],
      text['quickDrop.clearEnded'],
      fill(language, 'quickDrop.cancelBatchNamed', { action: actionName(language, 'webp') }),
      fill(language, 'quickDrop.cancelNamed', { name: 'clip.mp4' }),
      fill(language, 'quickDrop.openNamed', { name: 'b.mp4' }),
      fill(language, 'quickDrop.showNamed', { name: 'b.mp4' }),
      fill(language, 'quickDrop.retryNamed', { name: 'c.mp4' }),
    ]);
  });
});

// ---- Review of the batch: focus, announcements and races -------------------

/** Records every change of the live regions, from now on. */
function watchRegions() {
  let seen = 0;
  const observer = new MutationObserver((records) => {
    seen += records.length;
  });
  for (const region of regions()) {
    observer.observe(region, { childList: true, characterData: true, subtree: true });
  }
  // What was seen since the last look; records not delivered yet count too.
  return {
    changes: () => {
      const total = seen + observer.takeRecords().length;
      seen = 0;
      return total;
    },
  };
}

const later = () => new Promise((resolve) => setTimeout(resolve, 0));

test('s010_r3_drop_on_quick_drop_keeps_focus', async () => {
  await start('en', { snapshot: { waiting: waiting({ total: 1, cards: [card('png')] }) } });
  const choose = button('Choose files');
  choose.focus();
  // Quick Drop is already the screen: nothing goes away, so the focus stays.
  send({ drag: 'enter' });
  send({ drag: 'drop' });
  await later();
  expect(document.activeElement).toBe(choose);
});

test('s010_r36_repeated_announcement_changes_the_region_again', async () => {
  await eachLanguage(async (language) => {
    await start(language, {
      snapshot: { batches: [batch({ slots: [slot({ state: 'done', resultName: 'a.webp' })] })] },
    });
    const ended = { batch: 1, done: 1, failed: 0, cancelled: 0 };
    send({ batchEnded: ended });
    const said = status();
    expect(said).not.toBe('');
    const watch = watchRegions();
    // The very same text again must still be a change a screen reader sees.
    send({ batchEnded: ended });
    expect(status()).toBe(said);
    expect(watch.changes()).toBeGreaterThan(0);
    send({ batchEnded: ended });
    expect(status()).toBe(said);
    expect(watch.changes()).toBeGreaterThan(0);
  });
});

test('s010_r36_open_question_has_its_own_live_region_and_repeats_on_close', async () => {
  await start('en', { snapshot: { batches: [batch({ slots: [slot({ state: 'failed', failure: 'other' })] })] } });
  send({ batchEnded: { batch: 1, done: 0, failed: 1, cancelled: 0 } });
  const before = status();
  expect(before).not.toBe('');
  send({ question: { batch: 3, folder: 'C:\\locked' } });
  const dialog = screen.getByRole('dialog');
  const inside = () =>
    [...dialog.querySelectorAll<HTMLElement>('[data-announcer]')].map((region) => region.textContent).join('');
  // What was said before the question opened is not said again inside it.
  expect(inside()).toBe('');
  // The page behind a modal dialog is inert: what is said now is also in it.
  send({ batchEnded: { batch: 1, done: 0, failed: 1, cancelled: 0 } });
  send({ batchEnded: { batch: 1, done: 1, failed: 0, cancelled: 0 } });
  const said = fill('en', 'announce.batchEnded', {
    action: actionName('en', 'webp'),
    summary: fill('en', 'quickDrop.summary', { done: 1, failed: 0, cancelled: 0 }),
  });
  expect(inside()).toBe(said);
  expect([...dialog.querySelectorAll('[data-announcer]')].every((r) => r.getAttribute('role') === 'status')).toBe(true);
  // When the question closes, what was said while it was open is said again.
  const watch = watchRegions();
  send({ questionClosed: { batch: 3 } });
  await later();
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(status()).toContain(said);
  expect(watch.changes()).toBeGreaterThan(0);
  // Nothing is said again at the next close.
  send({ question: { batch: 4, folder: 'D:\\other' } });
  send({ questionClosed: { batch: 4 } });
  await later();
  expect(status()).toContain(said);
  expect(watch.changes()).toBe(0);
});

test('s010_r36_close_question_has_its_own_live_region', async () => {
  await start('en', { snapshot: { batches: [batch({ slots: [slot({ state: 'done', resultName: 'a.webp' })] })] } });
  sendClose({ open: 1 });
  flushSync();
  const dialog = screen.getByRole('dialog');
  send({ batchEnded: { batch: 1, done: 1, failed: 0, cancelled: 0 } });
  expect(
    within(dialog)
      .getAllByRole('status')
      .map((r) => r.textContent)
      .join(''),
  ).toContain('WebP');
});

test('s010_r36_reading_end_is_said_when_the_first_notice_already_ended', async () => {
  await eachLanguage(async (language, text) => {
    await start(language);
    // A folder that cannot be listed: the first notice is already not reading.
    send({ waiting: waiting({ revision: 8, reading: false, read: 1, total: 1, withoutCard: [] }) });
    expect(status()).toBe(
      fill(language, 'announce.readingEnded', {
        files: plural(language, 'quickDrop.filesRead', 1),
        actions: plural(language, 'quickDrop.actionsCount', 0),
      }),
    );
    // A folder with no file in it.
    send({ waiting: waiting({ revision: 9, total: 0, noFileFound: true }) });
    expect(status()).toBe(text['quickDrop.noFileFound']);
    // Clearing says nothing.
    const watch = watchRegions();
    send({ waiting: waiting({ revision: 10 }) });
    expect(watch.changes()).toBe(0);
    expect(status()).toBe(text['quickDrop.noFileFound']);
  });
});

test('s010_r21_refusal_goes_when_the_files_change_or_are_cleared', async () => {
  const answers: NonNullable<CoreOptions['answers']> = {
    quick_drop_pick: () => {
      throw { code: 'changed' };
    },
  };
  await start('en', { answers, snapshot: { waiting: waiting({ revision: 9, total: 2, cards: [card('webp', 2)] }) } });
  const user = userEvent.setup();
  await user.click(cardButton('en', 'webp'));
  expect(screen.getByRole('alert')).toBeTruthy();
  // The core's next notice has other files: the refusal was about the old.
  send({ waiting: waiting({ revision: 10, total: 2, cards: [card('webp', 2)] }) });
  expect(screen.queryByRole('alert')).toBeNull();
  // A notice about the same files keeps what the user was told.
  await user.click(cardButton('en', 'webp'));
  send({ waiting: waiting({ revision: 10, total: 2, cards: [card('webp', 2)] }) });
  expect(screen.getByRole('alert')).toBeTruthy();
  // Clear files empties the screen, the refusal included.
  await user.click(button('Clear files'));
  expect(screen.queryByRole('alert')).toBeNull();
});

test('s010_r37_pending_focus_is_dropped_when_the_screen_goes_away', async () => {
  const answers: NonNullable<CoreOptions['answers']> = { quick_drop_pick: () => 5 };
  await start('en', { answers, snapshot: { waiting: waiting({ total: 1, cards: [card('webp')] }) } });
  const user = userEvent.setup();
  await user.click(cardButton('en', 'webp'));
  // The user leaves before the batch is on the page, and comes back.
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(screen.getByRole('button', { name: 'Quick Drop' }));
  const entry = screen.getByRole('button', { name: 'Quick Drop' });
  expect(document.activeElement).toBe(entry);
  send({ batchAdded: batch({ id: 5, slots: [slot({ batch: 5 })] }) });
  await later();
  expect(document.activeElement).toBe(entry);
});

test('s010_r31_retry_answer_does_not_undo_a_newer_notice', async () => {
  const failed = slot({ slot: 0, job: 10, state: 'failed', failure: 'other' });
  // The job fails at once: its notice comes before the answer to the retry.
  const answers: NonNullable<CoreOptions['answers']> = {
    quick_drop_retry: () => slot({ slot: 0, job: 20, state: 'waiting' }),
  };
  await start('en', {
    answers,
    snapshot: { batches: [batch({ slots: [failed] })] },
    onCall: ({ cmd }) => {
      if (cmd === 'quick_drop_retry') {
        sendQuickDrop({ jobs: [slot({ slot: 0, job: 20, state: 'failed', failure: 'other' })] });
        flushSync();
      }
    },
  });
  await userEvent.setup().click(button(fill('en', 'quickDrop.retryNamed', { name: 'clip.mp4' })));
  await later();
  expect(document.querySelector('[data-job="20"]')!.getAttribute('data-state')).toBe('failed');
});

// ---- Review of the batch: the focus when a control goes away ---------------

test('s010_n4_focus_stays_on_the_screen_when_cancel_and_retry_swap', async () => {
  const running = slot({ slot: 0, job: 10, state: 'running', progress: 4 });
  await start('en', { snapshot: { batches: [batch({ slots: [running] })] } });
  const user = userEvent.setup();
  const cancel = button(fill('en', 'quickDrop.cancelNamed', { name: 'clip.mp4' }));
  await user.click(cancel);
  expect(document.activeElement).toBe(cancel);
  send({ jobs: [slot({ slot: 0, job: 10, state: 'cancelled' })] });
  const retry = button(fill('en', 'quickDrop.retryNamed', { name: 'clip.mp4' }));
  await waitFor(() => expect(document.activeElement).toBe(retry));
  // And back: Retry becomes Cancel.
  await user.click(retry);
  send({ jobs: [slot({ slot: 0, job: 20, state: 'waiting' })] });
  await waitFor(() =>
    expect(document.activeElement).toBe(button(fill('en', 'quickDrop.cancelNamed', { name: 'clip.mp4' }))),
  );
});

test('s010_n4_focus_stays_on_the_screen_when_stop_and_clear_go', async () => {
  const calls = await start('en', {
    snapshot: { waiting: waiting({ reading: true, read: 1, total: 3 }) },
  });
  const user = userEvent.setup();
  await user.click(button('Stop reading'));
  expect(sent(calls, 'quick_drop_stop_reading')).toHaveLength(1);
  // Reading ended: Stop is gone, Clear files is the neighbour.
  send({ waiting: waiting({ revision: 8, reading: false, read: 1, total: 1, cards: [card('png')] }) });
  await waitFor(() => expect(document.activeElement).toBe(button('Clear files')));
  // Clear files empties the screen and goes: the focus goes to the drop button.
  await user.click(button('Clear files'));
  send({ waiting: waiting({ revision: 9 }) });
  await waitFor(() => expect(document.activeElement).toBe(button('Choose files')));
});

test('s010_n4_focus_stays_on_the_screen_when_clear_ended_goes', async () => {
  const answers: NonNullable<CoreOptions['answers']> = { quick_drop_clear_ended: () => [1] };
  const batches = [batch({ id: 1, slots: [slot({ batch: 1, state: 'done', resultName: 'clip.webp' })] })];
  await start('en', { answers, snapshot: { batches } });
  await userEvent.setup().click(button('Clear ended'));
  expect(document.querySelectorAll('.batch')).toHaveLength(0);
  await waitFor(() => expect(document.activeElement).toBe(button('Choose files')));
});

test('s010_n4_focus_the_user_moved_is_not_taken_back', async () => {
  const running = slot({ slot: 0, job: 10, state: 'running', progress: 4 });
  await start('en', { snapshot: { batches: [batch({ slots: [running] })] } });
  const user = userEvent.setup();
  await user.click(button(fill('en', 'quickDrop.cancelNamed', { name: 'clip.mp4' })));
  const choose = button('Choose files');
  choose.focus();
  send({ jobs: [slot({ slot: 0, job: 10, state: 'cancelled' })] });
  await later();
  expect(document.activeElement).toBe(choose);
});

// ---- Specs 014 to 017: the new cards and the name of a join ------------------

const joinCard = (action: 'join-gif' | 'join-webp' | 'join-mp4' = 'join-gif', extra: Partial<Card> = {}) =>
  card(action, 3, 3, { suggestedName: 'frame01', ...extra });

test('s014_r1_speed_cards_named_and_picked', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ revision: 4, total: 1, cards: [card('speed-2x'), card('speed-0.5x')] }) },
    });
    expect(cardItems().map((li) => li.querySelector('.card-name')?.textContent)).toEqual([
      text['action.speed-2x'],
      text['action.speed-0.5x'],
    ]);
    expect(text['action.speed-2x']).toBe(language === 'en' ? 'Speed 2x' : 'Velocidad 2x');
    await userEvent.setup().click(cardButton(language, 'speed-0.5x'));
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'speed-0.5x', revision: 4, name: null }]);
  });
});

test('s015_r1_mute_card_named_and_batch_heading', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, { snapshot: { waiting: waiting({ total: 1, cards: [card('mute')] }) } });
    expect(text['action.mute']).toBe(language === 'en' ? 'Mute' : 'Silenciar');
    await userEvent.setup().click(cardButton(language, 'mute'));
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'mute', revision: 7, name: null }]);
    send({ batchAdded: batch({ id: 2, action: 'mute', slots: [slot({ batch: 2 })] }) });
    const heading = document.getElementById('quick-drop-batch-title-2')!;
    expect(heading.textContent!.trim()).toBe(
      fill(language, 'quickDrop.batch', { action: text['action.mute'], ended: 0, total: 1 }),
    );
    // The named cancel button and the announcement use the same name.
    expect(button(fill(language, 'quickDrop.cancelBatchNamed', { action: text['action.mute'] }))).toBeTruthy();
    send({ batchEnded: { batch: 2, done: 1, failed: 0, cancelled: 0 } });
    expect(document.querySelector('[role="status"]')!.textContent).toContain(text['action.mute']);
  });
});

test('s016_r1_crop_cards_named_and_picked', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: {
        waiting: waiting({ total: 1, cards: [card('crop-1x1'), card('crop-9x16'), card('crop-16x9')] }),
      },
    });
    expect(cardItems().map((li) => li.querySelector('.card-name')?.textContent)).toEqual([
      language === 'en' ? 'Crop to 1:1' : 'Recortar a 1:1',
      language === 'en' ? 'Crop to 9:16' : 'Recortar a 9:16',
      language === 'en' ? 'Crop to 16:9' : 'Recortar a 16:9',
    ]);
    expect(text['action.crop-9x16']).toContain('9:16');
    await userEvent.setup().click(cardButton(language, 'crop-16x9'));
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'crop-16x9', revision: 7, name: null }]);
  });
});

test('s017_r1_join_cards_named', async () => {
  await eachLanguage(async (language) => {
    await start(language, {
      snapshot: {
        waiting: waiting({ total: 3, cards: [joinCard('join-gif'), joinCard('join-webp'), joinCard('join-mp4')] }),
      },
    });
    expect(cardItems().map((li) => li.querySelector('.card-name')?.textContent)).toEqual(
      (['join-gif', 'join-webp', 'join-mp4'] as const).map((id) => actionName(language, id)),
    );
    expect(actionName('en', 'join-gif')).toBe('Join into GIF');
    expect(actionName('es', 'join-webp')).toBe('Unir en WebP');
  });
});

test('s017_r2_join_card_asks_for_the_name_then_starts', async () => {
  await eachLanguage(async (language, text) => {
    const answers: NonNullable<CoreOptions['answers']> = { quick_drop_pick: () => 6 };
    const calls = await start(language, {
      answers,
      snapshot: { waiting: waiting({ revision: 3, total: 3, cards: [joinCard('join-gif'), card('png')] }) },
    });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'join-gif'));
    // Nothing starts; a form in the page, not a modal, holds the suggested name.
    expect(sent(calls, 'quick_drop_pick')).toEqual([]);
    expect(screen.queryByRole('dialog')).toBeNull();
    const form = screen.getByRole('form', { name: actionName(language, 'join-gif') });
    const field = within(form).getByLabelText(text['quickDrop.nameLabel']) as HTMLInputElement;
    expect(field.value).toBe('frame01');
    expect(document.activeElement).toBe(field);
    expect(field.selectionStart).toBe(0);
    expect(field.selectionEnd).toBe(7);
    // The form comes right after the cards.
    expect(form.previousElementSibling!.querySelector('.cards')).toBeTruthy();
    // Typing replaces the selected name; Enter starts with it.
    await user.keyboard('slides{Enter}');
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'join-gif', revision: 3, name: 'slides' }]);
    // The form closes and the new batch takes the focus (R37).
    expect(screen.queryByRole('form')).toBeNull();
    send({ batchAdded: batch({ id: 6, action: 'join-gif', slots: [slot({ batch: 6, name: 'frame01.png' })] }) });
    await waitFor(() => expect(document.activeElement).toBe(document.getElementById('quick-drop-batch-6')));
    expect(document.getElementById('quick-drop-batch-title-6')!.textContent).toContain(
      actionName(language, 'join-gif'),
    );
  });
});

test('s017_r2_main_button_starts_and_keyboard_reaches_everything', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ revision: 3, total: 3, cards: [joinCard('join-mp4')] }) },
    });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'join-mp4'));
    await user.tab();
    expect(nameOf(document.activeElement!)).toBe(text['quickDrop.nameStart']);
    await user.tab();
    expect(nameOf(document.activeElement!)).toBe(text['quickDrop.nameCancel']);
    await user.click(button(text['quickDrop.nameStart']));
    expect(sent(calls, 'quick_drop_pick')).toEqual([{ action: 'join-mp4', revision: 3, name: 'frame01' }]);
  });
});

test('s017_r3_escape_and_cancel_keep_files_and_cards', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ total: 3, cards: [joinCard('join-webp'), card('png')] }) },
    });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'join-webp'));
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('form')).toBeNull();
    expect(cardItems()).toHaveLength(2);
    expect(document.activeElement).toBe(cardButton(language, 'join-webp'));
    await user.click(cardButton(language, 'join-webp'));
    await user.click(button(text['quickDrop.nameCancel']));
    expect(screen.queryByRole('form')).toBeNull();
    expect(document.activeElement).toBe(cardButton(language, 'join-webp'));
    expect(sent(calls, 'quick_drop_pick')).toEqual([]);
    expect(sent(calls, 'quick_drop_clear_waiting')).toEqual([]);
  });
});

test('s017_r3_form_closes_when_the_waiting_files_change', async () => {
  await start('en', { snapshot: { waiting: waiting({ revision: 3, total: 3, cards: [joinCard()] }) } });
  const user = userEvent.setup();
  await user.click(cardButton('en', 'join-gif'));
  expect(screen.getByRole('form')).toBeTruthy();
  send({ waiting: waiting({ revision: 4, total: 4, cards: [joinCard()] }) });
  expect(screen.queryByRole('form')).toBeNull();
  // The same revision again does not matter; the focus stayed on the page.
  await waitFor(() => expect(document.activeElement).toBe(cardButton('en', 'join-gif')));
});

test('s017_r2_unavailable_join_card_only_says_why', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { waiting: waiting({ total: 3, cards: [joinCard('join-gif', { unavailable: 'missing' })] }) },
    });
    await userEvent.setup().click(cardButton(language, 'join-gif'));
    expect(screen.queryByRole('form')).toBeNull();
    expect(sent(calls, 'quick_drop_pick')).toEqual([]);
    expect(screen.getByRole('alert').textContent).toBe(
      fill(language, 'quickDrop.cardUnavailable', { reason: text['unavailable.missing'] }),
    );
  });
});

test('s017_r2_refusal_closes_the_form_and_shows', async () => {
  await eachLanguage(async (language, text) => {
    const answers: NonNullable<CoreOptions['answers']> = {
      quick_drop_pick: () => {
        throw { code: 'changed' };
      },
    };
    await start(language, { answers, snapshot: { waiting: waiting({ total: 3, cards: [joinCard()] }) } });
    const user = userEvent.setup();
    await user.click(cardButton(language, 'join-gif'));
    await user.keyboard('{Enter}');
    expect(screen.queryByRole('form')).toBeNull();
    expect(screen.getByRole('alert').textContent).toBe(text['quickDrop.refusal.changed']);
    expect(cardItems()).toHaveLength(1);
  });
});
