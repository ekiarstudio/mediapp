import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

const root = join(import.meta.dirname, '..', '..');
const script = join(root, 'scripts', 'check-specs.mjs');
const fixture = (name) => join(root, 'scripts', 'fixtures', 'specs', name);

function run(...args) {
  const result = spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });
  return { code: result.status, out: result.stdout, err: result.stderr };
}

test('s001_r12_command_prints_annotations_and_exit_code', () => {
  const failing = run(fixture('coverage'));
  expect(failing.code).toBe(1);
  const lines = failing.out.split('\n').filter((line) => line.startsWith('::error '));
  // One line per problem, in GitHub's annotation format.
  expect(lines).toContain(
    '::error file=tests/app.test.ts,line=42,title=Spec check S001-R12::Test "s001_r99_unknown_requirement" names S001-R99, which no spec defines.',
  );
  expect(
    lines.some((line) =>
      line.startsWith('::error file=specs/001-done/spec.md,line=10,title=Spec check S001-R11::S001-R2 has no test.'),
    ),
  ).toBe(true);
  expect(failing.out).toMatch(/Spec check failed: \d+ problems?\./);

  const passing = run(fixture('status-note'));
  expect(passing.code).toBe(0);
  expect(passing.out).not.toContain('::error');
  expect(passing.out).toMatch(/Spec check passed/);
});

test('s001_r13_command_names_a_file_with_an_unknown_status', () => {
  const result = run(fixture('status-unknown'));
  expect(result.code).toBe(1);
  expect(result.out).toMatch(
    /^::error file=specs\/001-example\/spec\.md,line=5,title=Spec check S001-R13::Unknown status "Finished"/m,
  );
});

test('s001_r11_command_can_treat_a_spec_as_implemented', () => {
  // The spec is In progress, so its untested requirement is allowed...
  expect(run(fixture('status-in-progress')).code).toBe(0);
  // ...unless the spec is treated as Implemented.
  const forced = run('--implemented', 'S001', fixture('status-in-progress'));
  expect(forced.code).toBe(1);
  expect(forced.out).toContain('title=Spec check S001-R11::S001-R1 has no test.');
});

test('s001_r11_command_rejects_unknown_options', () => {
  const result = run('--bogus');
  expect(result.code).toBe(2);
  expect(result.err).toMatch(/Usage/);
});

test('s001_r14_spec_check_runs_in_ci_and_locally', () => {
  const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  expect(pkg.scripts.specs).toBe('node scripts/check-specs.mjs');
  // The workflow half of this test is added with the CI workflow (T17).
});
