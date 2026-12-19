// The rules of the steps that the page follows before it asks the core
// (spec 018).
import { expect, test } from 'vitest';
import { CORNERS, area, cropOf, ratio, reshaped, resized } from '../../src/tools/area.ts';
import {
  exampleName,
  fittingKinds,
  offeredFormats,
  parseNumber,
  parseTime,
  possibleKinds,
  stepsText,
  stepsThere,
  takesOf,
  timeText,
} from '../../src/tools/steps.ts';
import { SHAPES, type Crop } from '../../src/tools/types.ts';
import AREAS from '../fixtures/crop-areas.json';
import { file, image, steps } from './tools.ts';

type Case = { name: string; crop: Crop; size: [number, number]; area: number[] | null };
const CASES = AREAS as Case[];

test.each(CASES)('s018_r14_area_on_other_sizes: $name', ({ crop, size: [width, height], area: expected }) => {
  const kept = area(crop, { width, height });
  expect(kept && [kept.x, kept.y, kept.width, kept.height]).toEqual(expected);
});

test('s018_r13_area_even_and_at_least_16', () => {
  const size = { width: 1919, height: 1079 };
  for (const shape of SHAPES) {
    for (const corner of CORNERS) {
      for (const [dx, dy] of [
        [-5000, -5000],
        [5000, 5000],
        [37, -11],
        [-301, 8],
      ]) {
        const from = area({ shape, x: 0.45, y: 0.55, width: 0.4, height: 0.4 }, size)!;
        const now = area(resized(shape, from, size, corner, dx, dy), size)!;
        const said = `${shape} ${corner} ${dx} ${dy}`;
        for (const value of Object.values(now)) expect(value % 2, said).toBe(0);
        expect(Math.min(now.width, now.height), said).toBeGreaterThanOrEqual(16);
        expect(now.x + now.width, said).toBeLessThanOrEqual(size.width);
        expect(now.y + now.height, said).toBeLessThanOrEqual(size.height);
        const held = ratio(shape);
        // The shape is kept to the even pixel on each side.
        if (held) expect(Math.abs(now.width - now.height * held), said).toBeLessThanOrEqual(2 + 2 * held);
      }
    }
  }
});

test('s018_r13_shape_kept_around_the_same_centre', () => {
  const size = { width: 1920, height: 1080 };
  const free = cropOf('free', { x: 200, y: 100, width: 400, height: 300 }, size);
  const square = reshaped(free, '1:1', size);
  expect(square).toMatchObject({ shape: '1:1', x: free.x, y: free.y });
  // Back to free: the same pixels as the shape kept.
  expect(area(reshaped(square, 'free', size), size)).toEqual(area(square, size));
});

test('s018_r12_times_typed', () => {
  expect(parseTime('1.5')).toBe(1.5);
  expect(parseTime('1,55')).toBe(1.55);
  expect(parseTime('2:03,04')).toBe(123.04);
  expect(parseTime('1:00:02.5')).toBe(3602.5);
  expect(parseTime('90')).toBe(90);
  for (const wrong of ['', 'a', '1:2:3:4', '-1', '1.2.3', '1:', '1.5:3']) expect(parseTime(wrong), wrong).toBeNull();
  expect(timeText('es', 123.04)).toBe('2:03,04');
  expect(timeText('en', 3602.5)).toBe('1:00:02.50');
  // The seconds never show as 60.
  expect(timeText('en', 59.999)).toBe('1:00.00');
  expect(parseNumber('0,25')).toBe(0.25);
  expect(parseNumber('2x')).toBeNull();
});

test('s018_r4_steps_always_in_order', () => {
  const all = steps('convert');
  all.mute = true;
  all.speed = 2;
  all.crop = steps('trim').crop;
  all.trim = steps('trim').trim;
  expect(stepsThere(all)).toEqual(['trim', 'crop', 'speed', 'mute', 'convert']);
});

test('s018_r3_steps_and_formats_that_fit_one_file', () => {
  expect(fittingKinds([])).toEqual(['trim', 'crop', 'speed', 'mute', 'convert']);
  expect(fittingKinds([image(1)])).toEqual(['convert']);
  expect(fittingKinds([image(1), file(2)])).toEqual(['trim', 'crop', 'speed', 'mute', 'convert']);
  expect(fittingKinds([image(1), file(2, { problem: 'cannot-read' })])).toEqual(['convert']);
  expect(offeredFormats([image(1)], false)).toEqual(['webp', 'png', 'jpg']);
  expect(offeredFormats([image(1), image(2)], true)).toEqual(['gif', 'webp', 'mp4']);
});

test('s018_r26_kind_a_recipe_takes', () => {
  expect(possibleKinds(steps('audio'))).toEqual(['video']);
  expect(takesOf(steps('audio'), 'image')).toBe('video');
  const webp = steps('convert', { convert: { format: 'webp', quality: 'normal', rate: null, side: null } });
  expect(takesOf(webp, 'image')).toBe('image');
  expect(takesOf(webp, null)).toBeNull();
  expect(takesOf(webp, 'audio')).toBeNull();
});

test('s018_r26_name_proposed_from_the_steps', () => {
  const some = steps('audio', { mute: true, convert: { format: 'webm', quality: 'high', rate: null, side: null } });
  expect(stepsText('en', some)).toBe('Speed 2x + Mute + Convert to WebM');
  expect(stepsText('es', { ...some, speed: 0.25 })).toBe('Velocidad 0,25x + Silenciar + Convertir a WebM');
  expect(exampleName('es', { ...some, takes: 'image' }, 'x2')).toBe('foto_x2.webm');
});
