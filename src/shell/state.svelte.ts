// The choices in effect and how they change (S002-R5 to R13, R20). The
// core keeps them; this module applies them at once and asks the core to
// save them, keeping a choice for the session when saving fails.
import { invoke } from '@tauri-apps/api/core';
import { resolveTheme, type ThemeChoice } from '../design/look.ts';
import type { Colour, Theme } from '../design/tokens.ts';
import { languageFromSystem, type Language } from '../i18n/index.ts';

export type KeptChoices = { theme?: ThemeChoice | null; colour?: Colour | null; language?: Language | null };

const DARK_QUERY = '(prefers-color-scheme: dark)';

function systemPrefersDark(): boolean {
  return typeof window.matchMedia === 'function' && window.matchMedia(DARK_QUERY).matches;
}

export class Shell {
  themeChoice = $state<ThemeChoice>('system');
  colour = $state<Colour>('violet');
  language = $state<Language>('en');
  systemDark = $state(false);
  theme: Theme = $derived(resolveTheme(this.themeChoice, this.systemDark));

  /** Starts from the kept choices; anything not kept gets its first value. */
  constructor(kept: KeptChoices, systemLanguages: readonly string[] | undefined) {
    this.themeChoice = kept.theme ?? 'system';
    this.colour = kept.colour ?? 'violet';
    this.language = kept.language ?? languageFromSystem(systemLanguages);
    this.systemDark = systemPrefersDark();
  }

  /** Follows the system's mode while the app is open (S002-R6). */
  followSystem(): () => void {
    if (typeof window.matchMedia !== 'function') return () => {};
    const query = window.matchMedia(DARK_QUERY);
    const changed = (event: MediaQueryListEvent) => {
      this.systemDark = event.matches;
    };
    query.addEventListener('change', changed);
    return () => query.removeEventListener('change', changed);
  }

  async setThemeChoice(choice: ThemeChoice): Promise<void> {
    // The title bar takes the choice, never a resolved mode (S002-R10). For
    // System, the core answers with the system's mode, so the look changes
    // in one step instead of after the page's query catches up. Light and
    // Dark need no answer, so the page changes at once (S002-N2).
    if (choice !== 'system') this.themeChoice = choice;
    try {
      const mode = await invoke<string>('set_title_bar_theme', { choice });
      if (choice === 'system') this.systemDark = mode === 'dark';
    } catch (error) {
      console.error('The title bar theme could not be set.', error);
      if (choice === 'system') this.systemDark = systemPrefersDark();
    }
    this.themeChoice = choice;
    await save({ theme: choice });
  }

  async setColour(colour: Colour): Promise<void> {
    this.colour = colour;
    await save({ colour });
  }

  async setLanguage(language: Language): Promise<void> {
    this.language = language;
    await save({ language });
  }
}

/** Asks the core to keep a choice; a failure keeps it for the session only. */
async function save(choices: KeptChoices): Promise<void> {
  try {
    await invoke('save_choices', { choices });
  } catch (error) {
    console.error('The choice could not be saved; it applies until the app closes.', error);
  }
}
