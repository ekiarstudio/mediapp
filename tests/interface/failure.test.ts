// A failed job's message (spec 003, R21): made from the step, the file and
// the reason when it is shown, in the language in effect then.
import { expect, test } from 'vitest';
import { REASONS, jobFailureText } from '../../src/shell/failure.ts';

test('s003_r21_failure_text_follows_language', () => {
  const failure = { step: 'speed', file: 'C:\\Videos\\holiday.mp4', reason: 'file-not-found' as const };
  // The same failure, shown again after the language changed, is in the
  // new language.
  expect(jobFailureText(failure, 'en')).toBe(
    'The step “speed” failed with C:\\Videos\\holiday.mp4: the file was not found.',
  );
  expect(jobFailureText(failure, 'es')).toBe(
    'El paso «speed» falló con C:\\Videos\\holiday.mp4: no se encontró el archivo.',
  );

  // Every reason of the list has its own text in each language.
  for (const language of ['en', 'es'] as const) {
    const texts = REASONS.map((reason) => jobFailureText({ step: 's', file: 'f', reason }, language));
    expect(new Set(texts).size, language).toBe(REASONS.length);
    for (const text of texts) expect(text).not.toMatch(/\{\w+\}/);
  }
  expect(REASONS).toEqual(['file-not-found', 'cannot-read', 'no-space', 'cannot-write', 'engine-stopped', 'other']);

  // A file name is shown as it is, even with braces or dollar signs.
  expect(jobFailureText({ step: 'a', file: '{reason} $& 50%.png', reason: 'no-space' }, 'en')).toBe(
    'The step “a” failed with {reason} $& 50%.png: there is not enough space.',
  );
});

test('s003_r21_failure_without_file', () => {
  // A job without files (text to an image, in later phases) names none.
  for (const file of [undefined, null, '']) {
    expect(jobFailureText({ step: 'draw', file, reason: 'engine-stopped' }, 'en')).toBe(
      'The step “draw” failed: the engine stopped.',
    );
    expect(jobFailureText({ step: 'draw', file, reason: 'other' }, 'es')).toBe(
      'El paso «draw» falló: ocurrió otro problema.',
    );
  }
});
