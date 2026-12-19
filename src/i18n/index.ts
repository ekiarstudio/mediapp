// The two interface languages (S002-R11 to R14).
import { en, type TextKey } from './en.ts';
import { es } from './es.ts';

export type Language = 'es' | 'en';
export type { TextKey };

export const texts: Record<Language, Record<TextKey, string>> = { es, en };

/** Each language's name, written in that language (S002-R14). */
export const LANGUAGE_NAMES: Record<Language, string> = { es: 'Español', en: 'English' };

/** The page's lang attribute for each language (S002-R29). */
export const LANGUAGE_TAGS: Record<Language, string> = { es: 'es-ES', en: 'en-US' };

/**
 * The language to use when the user has not chosen one (S002-R12): Spanish
 * for any variant of Spanish, English for anything else or nothing.
 */
export function languageFromSystem(preferred: readonly string[] | undefined): Language {
  const first = preferred?.[0]?.toLowerCase() ?? '';
  return first === 'es' || first.startsWith('es-') ? 'es' : 'en';
}

export function translate(language: Language, key: TextKey): string {
  return texts[language][key];
}

/** A number written the way the language does (S002-R11): grouping and all. */
export function formatNumber(language: Language, value: number): string {
  return new Intl.NumberFormat(LANGUAGE_TAGS[language]).format(value);
}

/** A share from 0 to 1 as a whole percentage in the language's own form. */
export function formatPercent(language: Language, share: number): string {
  return new Intl.NumberFormat(LANGUAGE_TAGS[language], { style: 'percent', maximumFractionDigits: 0 }).format(share);
}

/** A text with each {name} replaced by its value; numbers are formatted. */
export function fill(language: Language, key: TextKey, values: Record<string, string | number>): string {
  return translate(language, key).replace(/\{(\w+)\}/g, (whole, name: string) => {
    if (!(name in values)) return whole;
    const value = values[name];
    return typeof value === 'number' ? formatNumber(language, value) : value;
  });
}

/** The keys that have a form for one and a form for several: key.one, key.other. */
export type PluralBase =
  'quickDrop.reading' | 'quickDrop.filesRead' | 'quickDrop.actionsCount' | 'tools.run' | 'tile.steps';

/** The text for this many, in its one or other form. */
export function plural(
  language: Language,
  base: PluralBase,
  count: number,
  values: Record<string, string | number> = {},
): string {
  return fill(language, `${base}.${count === 1 ? 'one' : 'other'}`, { ...values, count });
}

/**
 * The close question's text for this many jobs: one form for one job,
 * another for several, and the finished text at zero (S003-R25).
 */
export function closeQuestionText(language: Language, count: number): string {
  if (count === 0) return translate(language, 'closeQuestion.finished');
  return fill(language, count === 1 ? 'closeQuestion.one' : 'closeQuestion.other', { count });
}
