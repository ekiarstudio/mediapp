// A pretend core for interface tests: answers the app's commands, records
// every call, and lets a test make a command fail. Also a controllable
// stand-in for the system's light or dark mode, and a fake of the channel
// the core opens the close question on.
import { mockIPC } from '@tauri-apps/api/mocks';
import { vi } from 'vitest';

export const VERSION = '9.8.7-test.1';

export type Call = { cmd: string; payload: unknown };

export type CloseNotice = { open: number } | { count: number };

// The channel the page gave to close_watch. The mock passes the page's own
// Channel object, so a notice is delivered by calling its handler.
let closeChannel: { onmessage: (notice: CloseNotice) => void } | null = null;

export function mockCore(
  options: { kept?: object; fail?: string[]; systemMode?: 'light' | 'dark'; onCall?: (call: Call) => void } = {},
) {
  const calls: Call[] = [];
  closeChannel = null;
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    options.onCall?.({ cmd, payload });
    if (options.fail?.includes(cmd)) throw new Error(`${cmd} failed`);
    switch (cmd) {
      case 'app_version':
        return VERSION;
      case 'shell_state':
        return options.kept ?? {};
      case 'set_title_bar_theme': {
        const choice = (payload as { choice: string }).choice;
        return choice === 'system' ? (options.systemMode ?? 'light') : choice;
      }
      case 'close_watch':
        closeChannel = (payload as { channel: NonNullable<typeof closeChannel> }).channel;
        return null;
      case 'save_choices':
      case 'app_ready':
      case 'close_question_shown':
      case 'close_answer':
        return null;
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  });
  return calls;
}

/** Sends a notice on the close channel, as the core does. */
export function sendClose(notice: CloseNotice) {
  if (!closeChannel) throw new Error('The page has not called close_watch.');
  closeChannel.onmessage(notice);
}

/**
 * jsdom has no modal dialogs: showModal and close only set or remove the
 * open attribute, and the dialog's cancel is fired by hand.
 */
export function stubDialogs() {
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
  };
}

/** A stand-in for matchMedia('(prefers-color-scheme: dark)'). */
export function mockSystemMode(dark: boolean) {
  const listeners = new Set<(event: MediaQueryListEvent) => void>();
  const query = {
    matches: dark,
    media: '(prefers-color-scheme: dark)',
    addEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => listeners.delete(listener),
  };
  vi.stubGlobal(
    'matchMedia',
    vi.fn(() => query),
  );
  return {
    set(nowDark: boolean) {
      query.matches = nowDark;
      for (const listener of listeners) listener({ matches: nowDark } as MediaQueryListEvent);
    },
  };
}

export function mockSystemLanguages(languages: string[]) {
  vi.spyOn(navigator, 'languages', 'get').mockReturnValue(languages);
}
