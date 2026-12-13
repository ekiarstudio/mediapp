import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

const root = join(import.meta.dirname, '..', '..');

test('s001_r19_contributing_note_states_policy', () => {
  const notePath = join(root, 'CONTRIBUTING.md');
  expect(existsSync(notePath), 'CONTRIBUTING.md must exist at the root').toBe(true);

  const note = readFileSync(notePath, 'utf8');
  expect(note).toMatch(/problem reports are welcome/i);
  expect(note).toMatch(/code from outside the studio is not accepted for now/i);

  const readme = readFileSync(join(root, 'README.md'), 'utf8');
  expect(readme).toMatch(/\]\(CONTRIBUTING\.md\)/);
});
