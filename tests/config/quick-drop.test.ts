import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { expect, test } from 'vitest';

// What keeps Quick Drop's test command and the system plugins out of the
// page's reach in a release, checked from the files alone: no window opens.

const root = join(import.meta.dirname, '..', '..');
const read = (path: string) => readFileSync(join(root, path), 'utf8');
const scripts: Record<string, string> = JSON.parse(read('package.json')).scripts;

test('s003_r30_release_build_has_no_test_steps', () => {
  // `npm run build` makes the release; the test steps and the command that
  // adds files without a drop (`quick_drop_test_add`) exist only with the
  // `test-steps` feature, which it never passes.
  const build = scripts.build;
  expect(build).toContain('tauri build');
  expect(build).not.toContain('test-steps');
  expect(build).not.toMatch(/(^|\s)(--features|-f|-F)(\s|=|$)/);
  expect(build).not.toContain('--all-features');
  // Nor is it on by default.
  const manifest = parse(read('src-tauri/Cargo.toml')) as {
    features?: Record<string, string[]>;
    dependencies?: Record<string, { features?: string[] } | string>;
  };
  expect(manifest.features?.default ?? []).not.toContain('test-steps');
  const engine = manifest.dependencies?.['mediapp-engine'];
  const engineFeatures = typeof engine === 'object' ? (engine.features ?? []) : [];
  expect(engineFeatures).not.toContain('test-steps');
});

test('s010_r29_no_capability_opens_plugins_to_the_page', () => {
  // The opener and dialog plugins are called from Rust only: no
  // capability file grants the page their commands, and the configuration
  // declares none inline.
  expect(existsSync(join(root, 'src-tauri', 'capabilities'))).toBe(false);
  const config = JSON.parse(read('src-tauri/tauri.conf.json'));
  expect(config.app?.security?.capabilities).toBeUndefined();
});
