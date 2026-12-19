import { expect, test } from 'vitest';
import { en } from '../../src/i18n/en.ts';
import { es } from '../../src/i18n/es.ts';
import { LANGUAGE_NAMES, LANGUAGE_TAGS, languageFromSystem } from '../../src/i18n/index.ts';

test('s002_r11_both_languages_have_the_same_texts', () => {
  expect(Object.keys(es).sort()).toEqual(Object.keys(en).sort());
  for (const [language, dictionary] of Object.entries({ es, en })) {
    for (const [key, value] of Object.entries(dictionary)) {
      expect(value.trim(), `${language} ${key}`).not.toBe('');
    }
  }
});

test('s018_n4_every_text_in_both_languages', () => {
  // The same places to fill in each text; its keys are checked above.
  const places = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
  for (const [key, value] of Object.entries(en)) expect(places(es[key as keyof typeof es]), key).toEqual(places(value));
});

test('s002_r12_language_from_system', () => {
  expect(languageFromSystem(['es-ES', 'en'])).toBe('es');
  expect(languageFromSystem(['es-MX'])).toBe('es');
  expect(languageFromSystem(['es-419'])).toBe('es');
  expect(languageFromSystem(['es'])).toBe('es');
  expect(languageFromSystem(['ES-us'])).toBe('es');
  expect(languageFromSystem(['ca-ES', 'es'])).toBe('en');
  expect(languageFromSystem(['fr-FR'])).toBe('en');
  expect(languageFromSystem(['en-GB'])).toBe('en');
  expect(languageFromSystem(['est'])).toBe('en');
  expect(languageFromSystem([])).toBe('en');
  expect(languageFromSystem(undefined)).toBe('en');
});

test('s002_r14_language_names_in_their_own_language', () => {
  expect(LANGUAGE_NAMES).toEqual({ es: 'Español', en: 'English' });
  expect(LANGUAGE_TAGS).toEqual({ es: 'es-ES', en: 'en-US' });
});
