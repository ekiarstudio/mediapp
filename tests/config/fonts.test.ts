// The fonts ship inside the interface build and nothing is fetched from
// the network (S002-R35, D-038). npm test builds the interface first.

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

const dist = join(import.meta.dirname, '..', '..', 'dist');

test('s002_r35_fonts_are_bundled', () => {
  if (!existsSync(dist)) throw new Error('dist is missing; npm test builds the interface first.');
  const assets = readdirSync(join(dist, 'assets'));
  // Manrope (variable) and IBM Plex Mono are in the build as font files.
  expect(assets.some((name) => /^manrope.*\.woff2$/i.test(name))).toBe(true);
  expect(assets.some((name) => /^ibm-plex-mono.*\.woff2$/i.test(name))).toBe(true);
  // The stylesheets and the page name no address outside the app.
  const files = [
    join(dist, 'index.html'),
    ...assets.filter((n) => /\.(css|js)$/.test(n)).map((n) => join(dist, 'assets', n)),
  ];
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    expect(text.match(/url\(\s*['"]?(?:https?:)?\/\//g), file).toBeNull();
    expect(text.match(/<link[^>]+href="https?:/g), file).toBeNull();
  }
});
