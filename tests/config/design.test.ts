// Checks of the shared values and the style rules (spec 002).

import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { expect, test } from 'vitest';
import { colours, COLOUR_NAMES, pairs, shared, type LookName } from '../../src/design/tokens.ts';

const root = join(import.meta.dirname, '..', '..');
const LOOKS: LookName[] = ['violet-light', 'violet-dark', 'orange-light', 'orange-dark'];

// WCAG 2.2 relative luminance and contrast ratio.
function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

test('s002_n1_declared_pairs_meet_aa', () => {
  const failures: string[] = [];
  for (const look of LOOKS) {
    for (const pair of pairs) {
      const ratio = contrast(colours[look][pair.foreground], colours[look][pair.background]);
      const minimum = pair.kind === 'text' ? 4.5 : 3;
      if (ratio < minimum) {
        failures.push(`${look}: ${pair.foreground} on ${pair.background} is ${ratio.toFixed(2)}, needs ${minimum}`);
      }
    }
  }
  expect(failures).toEqual([]);
  // The contrast formula itself: black on white is 21 to 1.
  expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5);
});

test('s002_r7_two_colours_in_both_themes', () => {
  expect(Object.keys(colours).sort()).toEqual([...LOOKS].sort());
  for (const look of LOOKS) {
    expect(Object.keys(colours[look]).sort()).toEqual([...COLOUR_NAMES].sort());
    for (const value of Object.values(colours[look])) expect(value).toMatch(/^#[0-9a-f]{6}$/);
  }
  // Violet and orange really differ in their accent.
  expect(colours['violet-light'].accent).not.toBe(colours['orange-light'].accent);
  expect(colours['violet-dark'].accent).not.toBe(colours['orange-dark'].accent);
});

const baseCss = readFileSync(join(root, 'src', 'design', 'base.css'), 'utf8');

test('s002_r28_focus_mark_uses_shared_focus_colour', () => {
  expect(baseCss).toMatch(/:focus-visible\s*\{[^}]*outline:\s*var\(--focus-width\) solid var\(--colour-focus\)/);
  // The focus mark passes 3 to 1 on every surface it can sit on, in every look.
  for (const look of LOOKS) {
    for (const surface of ['background', 'sidebar', 'surface', 'surface-raised', 'current-entry'] as const) {
      expect(contrast(colours[look].focus, colours[look][surface])).toBeGreaterThanOrEqual(3);
    }
  }
});

test('s002_n1_colour_samples_meet_aa', () => {
  // Each sample in Settings is a colour's accent in the theme in effect,
  // drawn on an option (surface-raised) or a checked option (current-entry)
  // of any look of that theme: 3 to 1, as a non-text part.
  for (const theme of ['light', 'dark'] as const) {
    for (const sample of ['violet', 'orange'] as const) {
      for (const look of ['violet', 'orange'] as const) {
        const accent = colours[`${sample}-${theme}`].accent;
        for (const surface of ['surface-raised', 'current-entry'] as const) {
          const ratio = contrast(accent, colours[`${look}-${theme}`][surface]);
          expect(ratio, `${sample} sample on ${look}-${theme} ${surface}`).toBeGreaterThanOrEqual(3);
        }
      }
    }
  }
});

test('s002_r32_reduced_motion_removes_animation', () => {
  const block = baseCss.match(/@media \(prefers-reduced-motion: reduce\)\s*\{([\s\S]*?)\n\}/)?.[1] ?? '';
  // !important: applyLook writes the value on the root element itself, and
  // only an important declaration wins over that.
  expect(block).toMatch(/--motion-fast:\s*0s !important/);
  expect(block).toMatch(/transition-duration:\s*0s !important/);
  expect(block).toMatch(/animation-duration:\s*0s !important/);
});

test('s002_r33_contrast_themes_keep_borders_and_focus', () => {
  expect(baseCss).toMatch(/@media \(forced-colors: active\)/);
  // The focus mark is an outline (kept by contrast themes), not a shadow.
  expect(baseCss).not.toMatch(/box-shadow/);
  // The current entry's border turns to the system highlight, in the
  // sidebar's own styles so it wins over the sidebar's colour.
  const sidebar = readFileSync(join(root, 'src', 'shell', 'Sidebar.svelte'), 'utf8');
  expect(sidebar).toMatch(
    /@media \(forced-colors: active\)\s*\{\s*\.entry\[aria-current='page'\]\s*\{\s*border-color: Highlight;/,
  );
  // Controls in the screens draw their boundary with a real border.
  for (const file of styleFiles().filter((f) => f.endsWith('.svelte'))) {
    expect(readFileSync(file, 'utf8')).not.toMatch(/box-shadow/);
  }
});

// Every .svelte and .css file of the interface outside src/design/.
function styleFiles(dir = join(root, 'src')): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === 'design' && dir.endsWith('src') ? [] : styleFiles(path);
    return /\.(svelte|css)$/.test(name) ? [path] : [];
  });
}

// What a screen may not write itself (S002-R34): colours, fonts, lengths,
// times, easing and font-size keywords. Only inside <style> blocks and
// style attributes; text and script are not style.
const FORBIDDEN: [string, RegExp][] = [
  ['colour literal', /#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?|oklch|lab|lch)\(/],
  [
    'named colour',
    /:[^;{}]*(?<![\w-])(?:white|black|red|green|blue|gray|grey|orange|purple|violet|yellow|pink|silver)(?![\w-])/,
  ],
  ['font name', /font-family:(?!\s*var\()/],
  ['length', /(?<![\w-])(?:\d*\.)?\d+(?:(?:px|rem|em|vh|vw|pt)\b|%(?![\w-]))/],
  ['time', /(?<![\w-])(?:\d*\.)?\d+m?s\b/],
  ['easing', /(?<![\w-])(?:ease(?:-in|-out|-in-out)?|linear|cubic-bezier)(?![\w-])/],
  ['font-size keyword', /font-size:\s*(?:x{0,3}-?small|medium|x{0,3}-?large|smaller|larger)\b/],
];

function styleText(file: string): string {
  const text = readFileSync(file, 'utf8');
  if (file.endsWith('.css')) return text;
  const blocks = [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]);
  const attributes = [...text.matchAll(/\sstyle="([^"]*)"/g)].map((m) => m[1]);
  return [...blocks, ...attributes].join('\n');
}

export function styleProblems(files: string[]): string[] {
  const problems: string[] = [];
  for (const file of files) {
    const style = styleText(file).replace(/\/\*[\s\S]*?\*\//g, '');
    for (const [what, pattern] of FORBIDDEN) {
      const found = style.match(pattern);
      if (found) problems.push(`${relative(root, file)}: ${what} "${found[0].trim()}"`);
    }
  }
  return problems;
}

test('s002_r34_screens_use_only_shared_values', () => {
  expect(styleFiles().length).toBeGreaterThan(0);
  expect(styleProblems(styleFiles())).toEqual([]);
  // Svelte transitions take their timing in script, outside the shared
  // values, so this spec uses none.
  for (const file of styleFiles()) expect(readFileSync(file, 'utf8')).not.toMatch(/\b(?:transition|in|out):\w+/);
});

test('s002_r30_sizes_are_relative', () => {
  // Every text size, space and the sidebar width are in rem, so they follow
  // the system's text size and display scaling.
  for (const [name, value] of Object.entries(shared)) {
    if (/^(text-|space-|sidebar-width|target-size|control-size|mark-size|content-max)/.test(name)) {
      expect(value, name).toMatch(/^\d*\.?\d+rem$/);
    }
  }
  expect(baseCss).toMatch(/html\s*\{[^}]*font-size:\s*100%/);
});
