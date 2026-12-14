// The close question of spec 003 (R25), with the core imitated: the core
// opens it and updates its number on the close channel; the page answers.
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import App from '../../src/App.svelte';
import { mockCore, mockSystemLanguages, mockSystemMode, sendClose, stubDialogs, type Call } from './core.ts';

beforeEach(() => {
  mockSystemMode(false);
  mockSystemLanguages(['en-US']);
  stubDialogs();
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** Renders the app and waits until it is ready and watching for a close. */
async function start(options: Parameters<typeof mockCore>[0] = {}) {
  const calls = mockCore(options);
  render(App);
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  expect(calls.filter((c) => c.cmd === 'close_watch')).toHaveLength(1);
  return calls;
}

/** The core opens the question, as on a close with jobs. */
function open(count: number) {
  sendClose({ open: count });
  flushSync();
  return screen.getByRole('dialog');
}

const answers = (calls: Call[]) => calls.filter((c) => c.cmd === 'close_answer').map((c) => c.payload);
const buttons = () => screen.getAllByRole('button').filter((b) => b.closest('dialog'));

test('s003_r25_question_text_and_count', async () => {
  const user = userEvent.setup();
  const calls = await start();

  const dialog = open(2);
  expect(dialog.hasAttribute('open')).toBe(true);
  expect(screen.getByRole('dialog', { name: 'Work in progress' })).toBe(dialog);
  expect(dialog.getAttribute('aria-describedby')).toBe('close-question-text');
  expect(dialog.querySelector('#close-question-text')?.textContent).toBe(
    '2 jobs are still waiting or running. Cancel them and quit?',
  );
  expect(buttons().map((b) => b.textContent?.trim())).toEqual(['Cancel and quit', 'Keep working']);
  // The core is told once the question is on screen (R26).
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('close_question_shown'));

  // The number follows the jobs as they end, with one form for one job.
  sendClose({ count: 1 });
  flushSync();
  expect(dialog.querySelector('#close-question-text')?.textContent).toBe(
    '1 job is still waiting or running. Cancel it and quit?',
  );

  await user.click(screen.getByRole('button', { name: 'Cancel and quit' }));
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'quit' }]));
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('s003_r25_question_text_and_count in Spanish', async () => {
  const user = userEvent.setup();
  const calls = await start({ kept: { language: 'es' } });

  const dialog = open(3);
  expect(screen.getByRole('dialog', { name: 'Trabajo en curso' })).toBe(dialog);
  expect(dialog.querySelector('#close-question-text')?.textContent).toBe(
    'Hay 3 trabajos en espera o en curso. ¿Cancelarlos y salir?',
  );
  sendClose({ count: 1 });
  flushSync();
  expect(dialog.querySelector('#close-question-text')?.textContent).toBe(
    'Hay 1 trabajo en espera o en curso. ¿Cancelarlo y salir?',
  );
  expect(buttons().map((b) => b.textContent?.trim())).toEqual(['Cancelar y salir', 'Seguir trabajando']);
  await user.click(screen.getByRole('button', { name: 'Seguir trabajando' }));
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'keep' }]));
});

test('s003_r25_escape_keeps_working', async () => {
  const user = userEvent.setup();
  const calls = await start();

  open(1);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'keep' }]));
  expect(screen.queryByRole('dialog')).toBeNull();

  // The dialog's own cancel (as the system fires it on Escape) also keeps
  // working, and a question answers only once.
  const dialog = open(1);
  const cancel = new Event('cancel', { cancelable: true });
  dialog.dispatchEvent(cancel);
  dialog.dispatchEvent(new Event('cancel', { cancelable: true }));
  expect(cancel.defaultPrevented).toBe(true);
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'keep' }, { answer: 'keep' }]));
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('s003_r25_focus_starts_on_keep_working', async () => {
  const user = userEvent.setup();
  const calls = await start();

  open(2);
  const keep = screen.getByRole('button', { name: 'Keep working' });
  expect(document.activeElement).toBe(keep);
  // Usable with the keyboard alone: Tab reaches the other answer, and
  // Enter chooses it.
  await user.tab({ shift: true });
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancel and quit' }));
  await user.keyboard('{Enter}');
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'quit' }]));
});

test('s003_r25_finished_text_at_zero', async () => {
  const user = userEvent.setup();
  const calls = await start();

  const dialog = open(1);
  sendClose({ count: 0 });
  flushSync();
  expect(dialog.querySelector('#close-question-text')?.textContent).toBe('The work has finished. Quit now?');
  // The answers become quit and keep working.
  expect(buttons().map((b) => b.textContent?.trim())).toEqual(['Quit', 'Keep working']);
  await user.click(screen.getByRole('button', { name: 'Quit' }));
  await waitFor(() => expect(answers(calls)).toEqual([{ answer: 'quit' }]));

  // A count with no question open opens nothing.
  sendClose({ count: 2 });
  flushSync();
  expect(screen.queryByRole('dialog')).toBeNull();
});
