// Spec 001's checks of the page, kept after spec 002 replaced it: the page
// shows the codename and the version, and tells the core the text it shows.
import { render, screen, waitFor } from '@testing-library/svelte';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, test, vi } from 'vitest';
import App from '../../src/App.svelte';
import { mockCore, VERSION } from './core.ts';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

test('s001_r1_page_shows_codename_and_version', async () => {
  const calls = mockCore();
  render(App);

  const codename = await screen.findByTestId('codename');
  const version = await screen.findByTestId('version');
  expect(codename.textContent).toBe('Mediapp');
  expect(version.textContent).toBe(VERSION);

  // The page reports the text it shows, once, after asking for the version.
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  const commands = calls.map((c) => c.cmd);
  expect(commands.indexOf('app_version')).toBeLessThan(commands.indexOf('app_ready'));
  expect(commands.filter((c) => c === 'app_ready')).toHaveLength(1);
  expect(calls.find((c) => c.cmd === 'app_ready')?.payload).toEqual({
    text: `${codename.textContent} ${version.textContent}`,
  });
});

test('s001_r1_page_without_version_does_not_report_ready', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  const calls = mockCore({ fail: ['app_version'] });
  render(App);

  // The codename is shown even when the core does not answer, the failure is
  // logged, and the shell is never told the page is ready with a wrong text.
  expect((await screen.findByTestId('codename')).textContent).toBe('Mediapp');
  expect(screen.queryByTestId('version')).toBeNull();
  await waitFor(() => expect(errors).toHaveBeenCalledWith('The core did not report its version.', expect.any(Error)));
  await new Promise((resolve) => setTimeout(resolve, 200));
  expect(calls.map((c) => c.cmd)).not.toContain('app_ready');
});

test('s001_r1_failed_ready_signal_is_logged', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  mockIPC((cmd) => {
    if (cmd === 'app_version') return VERSION;
    if (cmd === 'shell_state') return {};
    throw new Error('set_title failed');
  });
  render(App);

  // A shell that refuses the signal leaves a message, not an unhandled error.
  await waitFor(() =>
    expect(errors).toHaveBeenCalledWith('The shell did not accept the ready signal.', expect.any(Error)),
  );
});
