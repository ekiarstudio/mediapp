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
