import { render, screen, waitFor } from '@testing-library/svelte';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, test, vi } from 'vitest';
import App from '../../src/App.svelte';

afterEach(() => clearMocks());

// A version the page cannot know by itself: it must come from the core.
const VERSION = '9.8.7-test.1';

function mockCore() {
  const calls: { cmd: string; payload: unknown }[] = [];
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    if (cmd === 'app_version') return VERSION;
    if (cmd === 'app_ready') return null;
    throw new Error(`unexpected command ${cmd}`);
  });
  return calls;
}

test('s001_r1_page_shows_codename_and_version', async () => {
  const calls = mockCore();
  render(App);

  const shown = await screen.findByRole('heading', { name: `Mediapp ${VERSION}` });
  expect(shown.textContent).toBe(`Mediapp ${VERSION}`);

  // The page reports the text it actually rendered, once, after asking for
  // the version.
  await waitFor(() => expect(calls.map((call) => call.cmd)).toEqual(['app_version', 'app_ready']));
  expect(calls[1].payload).toEqual({ text: shown.textContent });
});

test('s001_r1_page_without_version_does_not_report_ready', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  const calls: string[] = [];
  mockIPC((cmd) => {
    calls.push(cmd);
    if (cmd === 'app_version') throw new Error('core unavailable');
    return null;
  });
  render(App);

  // The codename is shown even when the core does not answer, the failure is
  // logged, and the shell is never told the page is ready with a wrong text.
  expect((await screen.findByRole('heading')).textContent?.trim()).toBe('Mediapp');
  await waitFor(() => expect(errors).toHaveBeenCalledWith('The core did not report its version.', expect.any(Error)));
  expect(calls).toEqual(['app_version']);
  errors.mockRestore();
});

test('s001_r1_failed_ready_signal_is_logged', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  mockIPC((cmd) => {
    if (cmd === 'app_version') return VERSION;
    throw new Error('set_title failed');
  });
  render(App);

  // A shell that refuses the signal leaves a message, not an unhandled error.
  await waitFor(() =>
    expect(errors).toHaveBeenCalledWith('The shell did not accept the ready signal.', expect.any(Error)),
  );
  errors.mockRestore();
});
