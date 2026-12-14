// A pretend core for interface tests: answers the app's commands, records
// every call, and lets a test make a command fail. Also a controllable
// stand-in for the system's light or dark mode.
import { mockIPC } from '@tauri-apps/api/mocks';
import { vi } from 'vitest';

export const VERSION = '9.8.7-test.1';

export type Call = { cmd: string; payload: unknown };

export function mockCore(
  options: { kept?: object; fail?: string[]; systemMode?: 'light' | 'dark'; onCall?: (call: Call) => void } = {},
) {
  const calls: Call[] = [];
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
      case 'save_choices':
      case 'app_ready':
        return null;
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  });
  return calls;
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
