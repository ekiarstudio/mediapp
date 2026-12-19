// The app shell of spec 002: sidebar, Settings, looks, languages, focus.
import { render, screen, waitFor, within } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import userEvent from '@testing-library/user-event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import App from '../../src/App.svelte';
import { colours } from '../../src/design/tokens.ts';
import { en } from '../../src/i18n/en.ts';
import { es } from '../../src/i18n/es.ts';
import { ENTRIES, GROUPS } from '../../src/shell/entries.ts';
import Sidebar from '../../src/shell/Sidebar.svelte';
import { mockCore, mockSystemLanguages, mockSystemMode, VERSION, type Call } from './core.ts';

const root = document.documentElement;

beforeEach(() => {
  mockSystemMode(false);
  mockSystemLanguages(['en-US']);
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  root.removeAttribute('style');
  root.removeAttribute('lang');
  delete root.dataset.look;
});

/** Renders the app and waits until it has told the core it is ready. */
async function start(options: Parameters<typeof mockCore>[0] = {}) {
  const calls = mockCore(options);
  render(App);
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  return calls;
}

/** Renders the app and opens Settings by its entry, as a person does. */
async function startOnSettings(options: Parameters<typeof mockCore>[0] = {}) {
  const calls = await start(options);
  await userEvent.setup().click(document.querySelector('[data-entry="settings"]')!);
  return calls;
}

const saved = (calls: Call[]) => calls.filter((c) => c.cmd === 'save_choices').map((c) => c.payload);

test('s002_r1_entries_follow_s000_order', () => {
  // With every feature available, the sidebar shows S000's groups and order.
  const all = ENTRIES.map((entry) => ({ ...entry, available: true }));
  render(Sidebar, {
    entries: all,
    current: 'settings',
    language: 'en',
    codename: 'Mediapp',
    version: '1',
    onchoose: () => {},
  });
  const nav = screen.getByRole('navigation', { name: en['sidebar.label'] });
  expect(
    within(nav)
      .getAllByRole('heading')
      .map((h) => h.textContent),
  ).toEqual(['Make', 'Organize', 'Automate']);
  expect(
    within(nav)
      .getAllByRole('button')
      .map((b) => b.textContent),
  ).toEqual(['Quick Drop', 'Tools', 'Projects', 'Library', 'Workflows', 'Queue', 'Engines', 'Settings']);
  expect(GROUPS.map((g) => g.id)).toEqual(['make', 'organize', 'automate', 'bottom']);
});

test('s002_r2_only_available_entries_show', async () => {
  await start();
  const nav = screen.getByRole('navigation');
  expect(
    within(nav)
      .getAllByRole('button')
      .map((b) => b.textContent),
  ).toEqual(['Quick Drop', 'Tools', 'Library', 'Settings']);
  // Only the groups with an entry show their heading.
  expect(
    within(nav)
      .queryAllByRole('heading')
      .map((h) => h.textContent),
  ).toEqual(['Make', 'Organize']);
});

test('s002_r3_choosing_an_entry_marks_it_and_keeps_focus', async () => {
  const user = userEvent.setup();
  await start();
  const entry = screen.getByRole('button', { name: 'Settings' });
  await user.click(entry);
  expect(entry.getAttribute('aria-current')).toBe('page');
  expect(document.activeElement).toBe(entry);
  expect(screen.getByRole('heading', { level: 1, name: 'Settings' })).toBeTruthy();
});

test('s002_r4_sidebar_shows_codename_version_and_mark', async () => {
  const calls = await start();
  expect(screen.getByTestId('codename').textContent).toBe('Mediapp');
  const version = screen.getByTestId('version');
  expect(version.textContent).toBe(VERSION);
  // A screen reader hears the word before the number, in the language in
  // effect; the word is hidden text, not a label on a generic element.
  expect(version.parentElement?.textContent?.replace(/\s+/g, ' ').trim()).toBe(`Version ${VERSION}`);
  expect(version.parentElement?.querySelector('.visually-hidden')?.textContent).toBe('Version');
  expect(document.querySelector('[aria-label]:not(nav)')).toBeNull();
  // The mark is decorative: hidden from screen readers.
  expect(document.querySelector('.mark')?.getAttribute('aria-hidden')).toBe('true');
  // The window title gets the codename and the version.
  expect(calls.find((c) => c.cmd === 'app_ready')?.payload).toEqual({ text: `Mediapp ${VERSION}` });
});

test('s002_r5_three_theme_choices', async () => {
  await startOnSettings();
  const group = screen.getByRole('group', { name: 'Theme' });
  expect(
    within(group)
      .getAllByRole('radio')
      .map((r) => r.getAttribute('value')),
  ).toEqual(['system', 'light', 'dark']);
  expect(
    within(group)
      .getAllByRole('radio')
      .map((r) => r.parentElement?.textContent?.trim()),
  ).toEqual(['System', 'Light', 'Dark']);
});

test('s002_r6_system_follows_colour_scheme', async () => {
  const system = mockSystemMode(false);
  const user = userEvent.setup();
  await startOnSettings({ systemMode: 'dark' });
  expect(root.dataset.look).toBe('violet-light');
  // The system switches to dark while the app is open.
  system.set(true);
  await waitFor(() => expect(root.dataset.look).toBe('violet-dark'));
  system.set(false);
  await waitFor(() => expect(root.dataset.look).toBe('violet-light'));
  // With Dark chosen, a system change does nothing.
  await user.click(screen.getByRole('radio', { name: 'Dark' }));
  system.set(false);
  expect(root.dataset.look).toBe('violet-dark');
  // Dark, then System: the mode the core reports for the system applies at
  // once (here dark), not the page's possibly stale query.
  await user.click(screen.getByRole('radio', { name: 'System' }));
  await waitFor(() => expect(root.dataset.look).toBe('violet-dark'));
});

test('s002_r7_two_colours_in_both_themes', async () => {
  const user = userEvent.setup();
  await startOnSettings({ kept: { theme: 'light' } });
  const group = screen.getByRole('group', { name: 'Color' });
  expect(
    within(group)
      .getAllByRole('radio')
      .map((r) => r.getAttribute('value')),
  ).toEqual(['violet', 'orange']);
  await user.click(screen.getByRole('radio', { name: 'Orange' }));
  expect(root.dataset.look).toBe('orange-light');
  expect(root.style.getPropertyValue('--colour-accent')).toBe(colours['orange-light'].accent);
  await user.click(screen.getByRole('radio', { name: 'Dark' }));
  expect(root.dataset.look).toBe('orange-dark');
  expect(root.style.getPropertyValue('--colour-accent')).toBe(colours['orange-dark'].accent);
  // Each colour sample shows that colour's accent in the theme in effect.
  expect(root.style.getPropertyValue('--swatch-violet')).toBe(colours['violet-dark'].accent);
  expect(root.style.getPropertyValue('--swatch-orange')).toBe(colours['orange-dark'].accent);
});

test('s002_r8_defaults_are_system_and_violet', async () => {
  mockSystemMode(true);
  await startOnSettings({ kept: {} });
  expect((screen.getByRole('radio', { name: 'System' }) as HTMLInputElement).checked).toBe(true);
  expect((screen.getByRole('radio', { name: 'Violet' }) as HTMLInputElement).checked).toBe(true);
  expect(root.dataset.look).toBe('violet-dark');
});

test('s002_r9_change_applies_keeps_focus_and_saves', async () => {
  const user = userEvent.setup();
  const calls = await startOnSettings();
  const orange = screen.getByRole('radio', { name: 'Orange' });
  await user.click(orange);
  expect(root.dataset.look).toBe('orange-light');
  expect(document.activeElement).toBe(orange);
  const dark = screen.getByRole('radio', { name: 'Dark' });
  await user.click(dark);
  expect(root.dataset.look).toBe('orange-dark');
  expect(root.style.colorScheme).toBe('dark');
  expect(document.activeElement).toBe(dark);
  await waitFor(() =>
    expect(saved(calls)).toEqual([{ choices: { colour: 'orange' } }, { choices: { theme: 'dark' } }]),
  );
});

test('s002_r10_title_bar_follows_theme_choice', async () => {
  const user = userEvent.setup();
  const calls = await startOnSettings();
  for (const name of ['Dark', 'Light', 'System']) await user.click(screen.getByRole('radio', { name }));
  // The core receives the choice itself, never a resolved mode.
  expect(calls.filter((c) => c.cmd === 'set_title_bar_theme').map((c) => c.payload)).toEqual([
    { choice: 'dark' },
    { choice: 'light' },
    { choice: 'system' },
  ]);
});

test('s002_r11_no_untranslated_text_on_screen', async () => {
  const user = userEvent.setup();
  await startOnSettings();
  // Every visible text comes from the dictionary of the language in effect,
  // except the codename, the version and the two language names.
  const allowed = (dictionary: Record<string, string>) =>
    new Set([...Object.values(dictionary), 'Mediapp', VERSION, 'Español', 'English']);
  const texts = () =>
    [...document.body.querySelectorAll('*')]
      .flatMap((element) => [...element.childNodes])
      .filter((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim())
      .map((node) => node.textContent!.trim());
  for (const text of texts()) expect(allowed(en).has(text), text).toBe(true);
  await user.click(screen.getByRole('radio', { name: 'Español' }));
  for (const text of texts()) expect(allowed(es).has(text), text).toBe(true);
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Ajustes');
});

test('s002_r13_choice_applies_keeps_focus_and_saves', async () => {
  const user = userEvent.setup();
  const calls = await startOnSettings();
  const spanish = screen.getByRole('radio', { name: 'Español' });
  await user.click(spanish);
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Ajustes');
  expect(screen.getByRole('button', { name: 'Ajustes' })).toBeTruthy();
  expect(document.activeElement).toBe(spanish);
  await waitFor(() => expect(saved(calls)).toEqual([{ choices: { language: 'es' } }]));
  // A kept language wins over the system's.
  clearMocks();
  document.body.innerHTML = '';
  mockSystemLanguages(['es-ES']);
  await startOnSettings({ kept: { language: 'en' } });
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Settings');
});

test('s002_r12_language_follows_system_until_chosen', async () => {
  mockSystemLanguages(['es-MX', 'en']);
  await startOnSettings({ kept: {} });
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Ajustes');
  expect(root.lang).toBe('es-ES');
});

test('s002_r15_settings_has_appearance_and_language', async () => {
  await startOnSettings();
  const page = screen.getByRole('region', { name: 'Settings' });
  expect(
    within(page)
      .getAllByRole('heading', { level: 2 })
      .map((h) => h.textContent),
  ).toEqual(['Appearance', 'Language']);
  expect(within(page).getByRole('region', { name: 'Appearance' })).toBeTruthy();
  expect(within(page).getByRole('region', { name: 'Language' })).toBeTruthy();
});

test('s002_r17_ready_only_after_first_frame', async () => {
  let frames = 0;
  const original = window.requestAnimationFrame.bind(window);
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) =>
    original((time) => {
      frames += 1;
      callback(time);
    }),
  );
  mockSystemLanguages(['es-ES']);
  // What the page looks like at the moment it tells the core to show the
  // window.
  let atReady = { look: '', lang: '', heading: '', frames: 0 };
  const calls = mockCore({
    kept: { colour: 'orange', theme: 'dark' },
    onCall: (call) => {
      if (call.cmd !== 'app_ready') return;
      atReady = {
        look: root.dataset.look ?? '',
        lang: root.lang,
        heading: document.querySelector('h1')?.textContent ?? '',
        frames,
      };
    },
  });
  render(App);
  await waitFor(() => expect(calls.map((c) => c.cmd)).toContain('app_ready'));
  expect(atReady).toEqual({ look: 'orange-dark', lang: 'es-ES', heading: 'Soltar y listo', frames: 2 });
  expect(calls.at(-1)?.cmd).toBe('app_ready');
});

test('s002_r18_focus_starts_on_current_entry', async () => {
  await start();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Quick Drop' }));
});

test('s002_r20_failed_save_keeps_choice_for_session', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  const user = userEvent.setup();
  await startOnSettings({ fail: ['save_choices'] });
  await user.click(screen.getByRole('radio', { name: 'Orange' }));
  expect(root.dataset.look).toBe('orange-light');
  expect((screen.getByRole('radio', { name: 'Orange' }) as HTMLInputElement).checked).toBe(true);
  await waitFor(() =>
    expect(errors).toHaveBeenCalledWith(
      'The choice could not be saved; it applies until the app closes.',
      expect.any(Error),
    ),
  );
  // No message is shown to the user.
  expect(screen.queryByRole('alert')).toBeNull();
});

test('s002_r19_unreadable_choices_start_with_defaults', async () => {
  const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
  const calls = await startOnSettings({ fail: ['shell_state'] });
  expect(root.dataset.look).toBe('violet-light');
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Settings');
  expect(calls.map((c) => c.cmd)).toContain('app_ready');
  expect(errors).toHaveBeenCalled();
});

test('s002_r27_tab_order_follows_layout', async () => {
  const user = userEvent.setup();
  await startOnSettings();
  // Focus starts on the sidebar entry; Tab then reaches each group of
  // Settings in layout order, one stop per radio group.
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Settings' }));
  const stops: string[] = [];
  for (let i = 0; i < 3; i++) {
    await user.tab();
    const element = document.activeElement as HTMLInputElement;
    stops.push(`${element.name}:${element.value}`);
  }
  expect(stops).toEqual(['theme:system', 'colour:violet', 'language:en']);
  // Arrow keys move inside a group and choose.
  await user.tab({ shift: true });
  await user.tab({ shift: true });
  await user.keyboard('{ArrowRight}');
  expect((document.activeElement as HTMLInputElement).value).toBe('light');
  expect(root.dataset.look).toBe('violet-light');
});

test('s002_r29_controls_have_names_and_states', async () => {
  const user = userEvent.setup();
  await start();
  // Quick Drop is the current entry at start; opening Settings moves the mark.
  expect(screen.getByRole('button', { name: 'Quick Drop' }).getAttribute('aria-current')).toBe('page');
  expect(screen.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBeNull();
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  for (const name of ['System', 'Light', 'Dark', 'Violet', 'Orange', 'Español', 'English']) {
    expect(screen.getByRole('radio', { name })).toBeTruthy();
  }
  expect((screen.getByRole('radio', { name: 'English' }) as HTMLInputElement).checked).toBe(true);
  expect(screen.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBe('page');
  await user.click(screen.getByRole('radio', { name: 'Español' }));
  for (const name of ['Sistema', 'Claro', 'Oscuro', 'Violeta', 'Naranja', 'Español', 'English']) {
    expect(screen.getByRole('radio', { name })).toBeTruthy();
  }
  expect(screen.getByRole('group', { name: 'Tema' })).toBeTruthy();
  expect(screen.getByRole('navigation', { name: 'Secciones principales' })).toBeTruthy();
  // Each language name carries its own language.
  expect(screen.getByText('English').getAttribute('lang')).toBe('en-US');
  expect(screen.getByText('Español').getAttribute('lang')).toBe('es-ES');
});

test('s002_r29_page_language_follows_choice', async () => {
  const user = userEvent.setup();
  await startOnSettings();
  expect(root.lang).toBe('en-US');
  await user.click(screen.getByRole('radio', { name: 'Español' }));
  expect(root.lang).toBe('es-ES');
  await user.click(screen.getByRole('radio', { name: 'English' }));
  expect(root.lang).toBe('en-US');
});

test('s002_r31_sidebar_has_no_resize_or_collapse', async () => {
  await start();
  const sidebar = document.querySelector('.sidebar') as HTMLElement;
  // No control to collapse or resize: the only buttons are entries.
  expect(
    within(sidebar)
      .getAllByRole('button')
      .every((b) => b.classList.contains('entry')),
  ).toBe(true);
  expect(document.querySelector('[role="separator"]')).toBeNull();
  expect(getComputedStyle(sidebar).resize).not.toBe('horizontal');
});

test('s002_n2_look_and_language_change_is_quick', async () => {
  // A rough check in jsdom (plan 002, N2): from the click to the page root
  // carrying the new look or language, in one step. The real limit is
  // measured on the reference machine.
  await startOnSettings();
  const timed = (value: string, done: () => boolean) => {
    const input = document.querySelector<HTMLInputElement>(`input[value="${value}"]`)!;
    const started = performance.now();
    input.click();
    flushSync();
    const elapsed = performance.now() - started;
    expect(done(), value).toBe(true);
    return elapsed;
  };
  const times = [
    timed('dark', () => root.dataset.look === 'violet-dark' && root.style.colorScheme === 'dark'),
    timed('orange', () => root.dataset.look === 'orange-dark'),
    timed('es', () => root.lang === 'es-ES' && document.querySelector('h1')?.textContent === 'Ajustes'),
  ];
  for (const time of times) expect(time).toBeLessThan(100);
});
