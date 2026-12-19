// The rules of the steps the interface needs before it asks the core
// (spec 018): what a tool starts with, what fits, times as text, and the
// names of steps.
import { fill, formatNumber, translate, type Language, type TextKey } from '../i18n/index.ts';
import {
  FORMATS,
  JOIN_FORMATS,
  STEP_KINDS,
  type Convert,
  type Crop,
  type Format,
  type Kind,
  type StepKind,
  type Steps,
  type ToolFile,
  type ToolId,
} from './types.ts';

export const SPEEDS = [0.25, 0.5, 1.5, 2, 4];
export const LEAST_SPEED = 0.1;
export const MOST_SPEED = 10;
export const DEFAULT_SECONDS = 0.5;

export const convertTo = (format: Format): Convert => ({ format, quality: 'normal', rate: null, side: null });
export const wholePicture = (): Crop => ({ shape: 'free', x: 0.5, y: 0.5, width: 1, height: 1 });

const NONE: Steps = { takes: null, trim: null, crop: null, speed: null, mute: false, convert: null, join: null };

/** The steps a tool has when it is opened (S018-R2). */
export function ownSteps(tool: ToolId): Steps {
  switch (tool) {
    case 'convert':
      return { ...NONE, convert: convertTo('mp4') };
    case 'trim':
      return { ...NONE, trim: { start: 0, end: null }, crop: wholePicture() };
    case 'audio':
      return { ...NONE, speed: 2 };
    case 'animate':
      return { ...NONE, convert: convertTo('gif') };
  }
}

export function hasStep(steps: Steps, kind: StepKind): boolean {
  return kind === 'mute' ? steps.mute : steps[kind] !== null;
}

export const stepsThere = (steps: Steps): StepKind[] => STEP_KINDS.filter((kind) => hasStep(steps, kind));

/** True for a file that can be the sample (S018-R5). */
export const usable = (file: ToolFile): boolean => !file.problem && file.kind !== undefined;

/** The kinds of step that fit at least one file; every one with no file. */
export function fittingKinds(files: readonly ToolFile[]): StepKind[] {
  const some = files.filter(usable);
  if (some.length === 0) return [...STEP_KINDS];
  return STEP_KINDS.filter((kind) => some.some((file) => (kind === 'convert' ? file.formats.length > 0 : file.moves)));
}

/** The formats to offer for these files (S018-R17). */
export function offeredFormats(files: readonly ToolFile[], joining: boolean): Format[] {
  if (joining) return [...JOIN_FORMATS];
  const some = files.filter(usable);
  if (some.length === 0) return [...FORMATS];
  return FORMATS.filter((format) => some.some((file) => file.formats.includes(format)));
}

/** The format to start with for a sample that cannot have the one set. */
export function usualFormat(tool: ToolId, file: ToolFile): Format {
  const wanted: Format[] = tool === 'animate' ? ['gif', 'webp', 'mp4'] : ['mp4', 'webp'];
  const order = file.kind === 'image' ? (['webp', 'png'] as Format[]) : wanted;
  return order.find((format) => file.formats.includes(format)) ?? file.formats[0] ?? 'mp4';
}

export const hasQuality = (format: Format): boolean => format !== 'png' && format !== 'gif';
export const isAnimation = (format: Format): boolean => format === 'gif' || format === 'webp';

/** The kinds a recipe could take with these steps (S018-R26). */
export function possibleKinds(steps: Steps): Kind[] {
  if (steps.trim || steps.crop || steps.speed !== null || steps.mute) return ['video'];
  if (steps.join !== null) return ['image'];
  const format = steps.convert?.format;
  if (format === 'png' || format === 'jpg' || format === 'webp') return ['image', 'animation', 'video'];
  if (format === 'gif') return ['animation', 'video'];
  return ['video', 'animation', 'audio'];
}

/** The kind a recipe remembers: the one wanted, if its steps can take it. */
export function takesOf(steps: Steps, wanted: Kind | null): Kind | null {
  const kinds = possibleKinds(steps);
  if (kinds.length === 1) return steps.join === null ? kinds[0] : null;
  return wanted !== null && kinds.includes(wanted) ? wanted : null;
}

export const hundredths = (value: number): number => Math.round(value * 100) / 100;

const separator = (language: Language): string => (language === 'es' ? ',' : '.');

/** Seconds as text, to the hundredth: 1:02.50, or 1:00:02.50. */
export function timeText(language: Language, seconds: number): string {
  const all = Math.round(Math.max(0, seconds) * 100);
  const two = (value: number) => String(value).padStart(2, '0');
  const minutes = Math.floor(all / 6000);
  const rest = `${two(Math.floor((all % 6000) / 100))}${separator(language)}${two(all % 100)}`;
  return minutes < 60 ? `${minutes}:${rest}` : `${Math.floor(minutes / 60)}:${two(minutes % 60)}:${rest}`;
}

/** Typed seconds, minutes and hours, with a point or a comma; null if not a time. */
export function parseTime(text: string): number | null {
  const parts = text.trim().replace(',', '.').split(':');
  if (parts.length > 3) return null;
  const last = parts.pop()!;
  if (!/^(\d+(\.\d*)?|\.\d+)$/.test(last) || !parts.every((part) => /^\d+$/.test(part))) return null;
  const seconds = [...parts, last].reduce((all, part) => all * 60 + Number(part), 0);
  return Number.isFinite(seconds) && seconds <= 1e9 ? hundredths(seconds) : null;
}

/** A typed number with a point or a comma; null if it is not one. */
export function parseNumber(text: string): number | null {
  const value = text.trim().replace(',', '.');
  return /^(\d+(\.\d*)?|\.\d+)$/.test(value) ? Number(value) : null;
}

/** A format as it is written in texts. */
export const formatName = (format: Format): string => format.toUpperCase().replace('WEB', 'Web');

/** What a step is called in a list of them: "Speed 2x". */
export function stepText(language: Language, steps: Steps, kind: StepKind): string {
  if (kind === 'speed') return fill(language, 'step.speed.with', { speed: formatNumber(language, steps.speed ?? 1) });
  if (kind === 'crop' && steps.crop && steps.crop.shape !== 'free') {
    return fill(language, 'step.crop.with', { shape: steps.crop.shape });
  }
  if (kind === 'convert' && steps.convert) {
    return fill(language, steps.join === null ? 'step.convert.with' : 'step.join.with', {
      format: formatName(steps.convert.format),
    });
  }
  return translate(language, `step.${kind}` as TextKey);
}

/** Every step, in order: the name proposed for a recipe, and a batch's. */
export function stepsText(language: Language, steps: Steps): string {
  return stepsThere(steps)
    .map((kind) => stepText(language, steps, kind))
    .join(' + ');
}

/** An example of the name of a recipe's result, for its tile (S018-R32). */
export function exampleName(language: Language, steps: Steps, suffix: string | undefined): string {
  const still = steps.takes === 'image' || steps.join !== null;
  const name = translate(language, still ? 'tile.example.image' : 'tile.example.video');
  return `${name}${suffix ? `_${suffix}` : ''}.${steps.convert?.format ?? 'mp4'}`;
}

/** A code of the core as the reason a file or a run was left out. */
export function reasonText(language: Language, code: string, known: Record<string, string>): string {
  for (const base of ['tools.reason', 'unavailable']) {
    if (`${base}.${code}` in known) return translate(language, `${base}.${code}` as TextKey);
  }
  return translate(language, 'tools.reason.other');
}
