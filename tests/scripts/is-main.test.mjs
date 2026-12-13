import { mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { expect, test } from 'vitest';
import { isMain } from '../../scripts/is-main.mjs';

const scripts = join(import.meta.dirname, '..', '..', 'scripts');
const doctor = join(scripts, 'doctor.mjs');
const meta = (main) => ({ main, url: pathToFileURL(doctor).href });

// The tool check must run, and fail, on Node versions without
// import.meta.main, so the scripts' command guard cannot depend on it.
test('s001_r6_scripts_run_as_commands_on_any_node', () => {
  expect(isMain(meta(true), ['node', 'other.mjs'])).toBe(true);
  expect(isMain(meta(false), ['node', doctor])).toBe(false);
  // Without import.meta.main: the real paths are compared.
  expect(isMain(meta(undefined), ['node', doctor])).toBe(true);
  expect(isMain(meta(undefined), ['node', join(scripts, 'check-specs.mjs')])).toBe(false);
  expect(isMain(meta(undefined), ['node'])).toBe(false);
  expect(isMain(meta(undefined), ['node', join(scripts, 'missing.mjs')])).toBe(false);
  // Through a junction (Windows) or symlink to the scripts folder.
  const folder = mkdtempSync(join(tmpdir(), 'mediapp-is-main-'));
  try {
    const link = join(folder, 'link');
    symlinkSync(scripts, link, 'junction');
    expect(isMain(meta(undefined), ['node', join(link, 'doctor.mjs')])).toBe(true);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
