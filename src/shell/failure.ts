// A failed job's message, made when it is shown, in the language in effect
// then (S003-R21).
import { fill, translate, type Language } from '../i18n/index.ts';

/** The reasons a job fails for, as the core names them (S003-R21). */
export const REASONS = [
  'file-not-found',
  'cannot-read',
  'no-space',
  'cannot-write',
  'engine-stopped',
  'other',
] as const;
export type Reason = (typeof REASONS)[number];

/** What a failed job keeps: the step, the file when it has one, the reason. */
export type JobFailure = { step: string; file?: string | null; reason: Reason };

export function jobFailureText(failure: JobFailure, language: Language): string {
  const reason = translate(language, `failure.reason.${failure.reason}`);
  if (failure.file) return fill(language, 'failure.withFile', { step: failure.step, file: failure.file, reason });
  return fill(language, 'failure.withoutFile', { step: failure.step, reason });
}
