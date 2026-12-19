// A pretend core for interface tests: answers the app's commands, records
// every call, and lets a test make a command fail. Also a controllable
// stand-in for the system's light or dark mode, and a fake of the channel
// the core opens the close question on.
import { mockConvertFileSrc, mockIPC } from '@tauri-apps/api/mocks';
import { vi } from 'vitest';
import { NO_WAITING, type Notice, type Snapshot } from '../../src/quickdrop/types.ts';

export const VERSION = '9.8.7-test.1';

export type Call = { cmd: string; payload: unknown };

export type CloseNotice = { open: number } | { count: number };

// The channel the page gave to close_watch. The mock passes the page's own
// Channel object, so a notice is delivered by calling its handler.
let closeChannel: { onmessage: (notice: CloseNotice) => void } | null = null;

// The channel the page gave to quick_drop_watch (spec 010), the same way.
let quickDropChannel: { onmessage: (notice: Notice) => void } | null = null;

export type CoreOptions = {
  kept?: object;
  fail?: string[];
  systemMode?: 'light' | 'dark';
  onCall?: (call: Call) => void;
  /** What quick_drop_watch answers; an empty Quick Drop by default. */
  snapshot?: Partial<Snapshot>;
  /**
   * What a Quick Drop command answers, by command name. A function answers
   * with its result, or throws what the core would refuse with.
   */
  answers?: Record<string, (payload: unknown) => unknown>;
};

export function mockCore(options: CoreOptions = {}) {
  const calls: Call[] = [];
  closeChannel = null;
  quickDropChannel = null;
  mockConvertFileSrc('windows');
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    options.onCall?.({ cmd, payload });
    if (options.fail?.includes(cmd)) throw new Error(`${cmd} failed`);
    if (options.answers && cmd in options.answers) return options.answers[cmd](payload);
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
      case 'quick_drop_watch':
        quickDropChannel = (payload as { channel: NonNullable<typeof quickDropChannel> }).channel;
        return { waiting: NO_WAITING, tools: [], batches: [], question: null, ...options.snapshot };
      case 'recipes_list':
        return { recipes: [], pinned: [] };
      case 'drop_take':
        return true;
      case 'tool_check':
        return { revision: 0, runs: 0, files: [] };
      case 'tool_choose':
      case 'tool_stop_reading':
      case 'tool_remove':
      case 'recipe_run':
      case 'recipe_show':
      case 'quick_drop_choose':
      case 'quick_drop_stop_reading':
      case 'quick_drop_clear_waiting':
      case 'quick_drop_cancel':
      case 'quick_drop_open':
      case 'quick_drop_show':
      case 'destination_choose':
      case 'destination_decline':
        return null;
      case 'quick_drop_pick':
        return 1;
      case 'quick_drop_retry':
        return null;
      case 'quick_drop_clear_ended':
        return [];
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

/** Sends a notice on Quick Drop's channel, as the core does. */
export function sendQuickDrop(notice: Notice) {
  if (!quickDropChannel) throw new Error('The page has not called quick_drop_watch.');
  quickDropChannel.onmessage(notice);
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
