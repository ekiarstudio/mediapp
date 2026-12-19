// What the interface tests of spec 018 share: files, recipes and the app
// started in a language with the core imitated.
import { cleanup, render, screen, waitFor } from '@testing-library/svelte';
import { clearMocks } from '@tauri-apps/api/mocks';
import { flushSync } from 'svelte';
import { expect } from 'vitest';
import App from '../../src/App.svelte';
import { en } from '../../src/i18n/en.ts';
import { es } from '../../src/i18n/es.ts';
import type { Language } from '../../src/i18n/index.ts';
import { ownSteps } from '../../src/tools/steps.ts';
import {
  noFiles,
  type Check,
  type Recipe,
  type Steps,
  type ToolFile,
  type ToolFiles,
  type ToolId,
} from '../../src/tools/types.ts';
import { mockCore, sendQuickDrop, type Call, type CoreOptions } from './core.ts';

export const file = (id: number, over: Partial<ToolFile> = {}): ToolFile => ({
  id,
  name: `clip${id}.mp4`,
  path: `C:\\clips\\clip${id}.mp4`,
  kind: 'video',
  width: 1920,
  height: 1080,
  start: 0,
  duration: 10,
  rate: 25,
  sound: true,
  moves: true,
  formats: ['mp4', 'webm', 'mov', 'mkv', 'gif', 'webp', 'png', 'jpg'],
  ...over,
});

export const image = (id: number, over: Partial<ToolFile> = {}): ToolFile =>
  file(id, {
    name: `photo${id}.png`,
    kind: 'image',
    duration: undefined,
    rate: undefined,
    sound: false,
    moves: false,
    formats: ['png', 'jpg', 'webp'],
    ...over,
  });

export const files = (tool: ToolId, list: ToolFile[], over: Partial<ToolFiles> = {}): ToolFiles => ({
  ...noFiles(tool),
  revision: 3,
  read: list.length,
  total: list.length,
  files: list,
  ...over,
});

export const check = (over: Partial<Check> = {}): Check => ({ revision: 3, runs: 1, files: [], ...over });

export const steps = (tool: ToolId, over: Partial<Steps> = {}): Steps => ({ ...ownSteps(tool), ...over });

export const recipe = (id: string, name: string, over: Partial<Recipe> = {}): Recipe => ({
  id,
  name,
  steps: steps('convert', { takes: 'video' }),
  tool: 'convert',
  pinned: false,
  ...over,
});

/** Runs a check once in each language, from a clean page. */
export async function eachLanguage(run: (language: Language, text: typeof en) => Promise<void>) {
  for (const [language, text] of [
    ['en', en],
    ['es', es],
  ] as [Language, typeof en][]) {
    cleanup();
    clearMocks();
    await run(language, text);
  }
}

export const send = (notice: Parameters<typeof sendQuickDrop>[0]) => {
  sendQuickDrop(notice);
  flushSync();
};

export async function start(language: Language, options: CoreOptions = {}): Promise<Call[]> {
  const calls = mockCore({ ...options, kept: { language, ...options.kept } });
  render(App);
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  return calls;
}

export const sent = (calls: Call[], cmd: string) => calls.filter((c) => c.cmd === cmd).map((c) => c.payload);
export const last = (calls: Call[], cmd: string) => sent(calls, cmd).at(-1) as Record<string, unknown>;
export const button = (name: string | RegExp) => screen.getByRole('button', { name });
export const crop = (part: string) => document.querySelector<HTMLElement>(`[data-crop="${part}"]`)!;
export const time = (part: string) => document.querySelector<HTMLElement>(`[data-time="${part}"]`)!;
