// Applies a look to the page: writes every shared value as a CSS custom
// property on the page root, in one step, so no frame mixes two looks
// (S002-R9, S002-N2).

import { colours, scrims, shared, type Colour, type LookName, type Theme } from './tokens.ts';

export type ThemeChoice = 'system' | Theme;

/** The light or dark theme a choice gives, with the system's mode for System. */
export function resolveTheme(choice: ThemeChoice, systemIsDark: boolean): Theme {
  if (choice === 'system') return systemIsDark ? 'dark' : 'light';
  return choice;
}

export function lookName(colour: Colour, theme: Theme): LookName {
  return `${colour}-${theme}`;
}

/** The CSS properties for a look: --colour-* and every shared value. */
export function lookProperties(look: LookName): Record<string, string> {
  const properties: Record<string, string> = {};
  for (const [name, value] of Object.entries(colours[look])) properties[`--colour-${name}`] = value;
  for (const [name, value] of Object.entries(shared)) properties[`--${name}`] = value;
  properties['--scrim'] = scrims[look];
  // The colour samples in Settings: each colour's accent in this theme, so a
  // sample shows what choosing it gives (D-040).
  const theme = look.endsWith('dark') ? 'dark' : 'light';
  for (const colour of ['violet', 'orange'] as const) {
    properties[`--swatch-${colour}`] = colours[`${colour}-${theme}`].accent;
  }
  return properties;
}

export function applyLook(root: HTMLElement, colour: Colour, theme: Theme): void {
  for (const [name, value] of Object.entries(lookProperties(lookName(colour, theme)))) {
    root.style.setProperty(name, value);
  }
  root.style.colorScheme = theme;
  root.dataset.look = lookName(colour, theme);
}
