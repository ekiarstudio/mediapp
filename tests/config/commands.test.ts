import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { buildCommand, buildScript, testBuildSteps } from '../../scripts/build-for-tests.mjs';
import { removeSourceMaps } from '../../scripts/remove-source-maps.mjs';
import { offlineCommand } from '../../scripts/test-offline.mjs';
import viteConfig from '../../vite.config.ts';

const root = join(import.meta.dirname, '..', '..');
const read = (path: string) => readFileSync(join(root, path), 'utf8');
const scripts: Record<string, string> = JSON.parse(read('package.json')).scripts;
const steps = (name: string) => scripts[name].split('&&').map((step) => step.trim());

// The jobs of S001-R5 and the plan's commands, in the plan's order.
const JOBS = ['dev', 'check', 'test', 'test:offline', 'build', 'specs', 'licenses', 'doctor'];
const run = (name: string) => (name === 'test' ? 'npm test' : `npm run ${name}`);

test('s001_r5_one_documented_script_per_job', () => {
  // Each job has its script, in the plan's order.
  const names = Object.keys(scripts);
  expect(names.filter((name) => JOBS.includes(name))).toEqual(JOBS);

  // Each runs the plan's steps, in order.
  expect(steps('check')).toEqual([
    'npm run interface:build',
    'cargo fmt --all --check',
    'cargo clippy --workspace --all-targets --locked -- -D warnings',
    'svelte-check --fail-on-warnings',
    'prettier --check .',
  ]);
  expect(steps('test')).toEqual([
    'node scripts/build-for-tests.mjs',
    'cargo test --workspace --locked',
    'vitest run',
    'node scripts/check-specs.mjs',
  ]);
  // On Windows npm test first makes the release build that the real-app
  // tests run against; elsewhere it builds the interface only.
  expect(buildScript('win32')).toBe('build');
  for (const platform of ['linux', 'darwin'] as const) expect(buildScript(platform)).toBe('interface:build');
  expect(buildCommand('win32', { npm_execpath: '/npm/bin/npm-cli.js' }).args).toEqual([
    '/npm/bin/npm-cli.js',
    'run',
    'build',
  ]);
  expect(buildCommand('linux', {})).toMatchObject({ command: 'npm', args: ['run', 'interface:build'] });
  // On Windows it also makes the test build of the real-app tests of spec
  // 010 once, before any test runs: a build made by the tests themselves ran
  // while other tests' apps were running and could not replace a running
  // program (S010 T17).
  expect(testBuildSteps('win32').map((step) => step.join(' '))).toEqual([
    'cargo build --release --locked -p mediapp --features test-steps,tauri/custom-protocol --target-dir target/quick-drop-test',
    'node scripts/ffmpeg.mjs --copy target/quick-drop-test/release/ffmpeg',
  ]);
  for (const platform of ['linux', 'darwin'] as const) expect(testBuildSteps(platform)).toEqual([]);
  expect(steps('build')).toEqual([
    'npm run interface:build',
    'node scripts/check-licenses.mjs --bundle',
    'node scripts/remove-source-maps.mjs',
    'tauri build --no-bundle --ci',
    // The pinned FFmpeg beside the executable (S005-R1, plan 005).
    'node scripts/ffmpeg.mjs --copy target/release/ffmpeg',
  ]);
  expect(steps('licenses')).toEqual([
    'node scripts/doctor.mjs --licenses',
    'node scripts/inventory.mjs',
    'node scripts/check-licenses.mjs',
    'cargo deny --locked check licenses',
  ]);
  expect(scripts['interface:build']).toBe('vite build');
  expect(scripts.specs).toBe('node scripts/check-specs.mjs');
  expect(scripts.doctor).toBe('node scripts/doctor.mjs');

  // AGENTS.md documents every script, the jobs by the command a contributor
  // types, and both ways to run npm in PowerShell (D-027).
  const agents = read('AGENTS.md');
  const section = agents.slice(
    agents.indexOf('## Commands'),
    agents.indexOf('\n## ', agents.indexOf('## Commands') + 1),
  );
  expect(section.length).toBeGreaterThan(20);
  for (const job of JOBS) expect(section, job).toContain(`\`${run(job)}\``);
  for (const name of names) expect(section, name).toContain(name);
  expect(section).toContain('Command Prompt');
  expect(section).toContain('Set-ExecutionPolicy -Scope CurrentUser RemoteSigned');

  // Prettier checks code and configuration only, never approved documents.
  const ignored = read('.prettierignore').split(/\r?\n/);
  for (const entry of ['specs/', 'docs/', '*.md']) expect(ignored).toContain(entry);
});

test('s001_r4_dev_command_is_wired', () => {
  // One command: the tool check, then Tauri, which starts Vite first.
  expect(steps('dev')).toEqual(['node scripts/doctor.mjs', 'tauri dev']);
  const tauri = JSON.parse(read('src-tauri/tauri.conf.json'));
  expect(tauri.build.beforeDevCommand).toBe('npm run interface:dev');
  expect(scripts['interface:dev']).toBe('vite');
  // The window loads the address Vite serves, and Vite never moves to
  // another port.
  expect(new URL(tauri.build.devUrl).port).toBe(String(viteConfig.server?.port));
  expect(viteConfig.server?.strictPort).toBe(true);
  // npm run build builds the interface itself, so Tauri must not do it again.
  expect(tauri.build.beforeBuildCommand).toBeUndefined();
  expect(tauri.build.frontendDist).toBe(`../${viteConfig.build?.outDir}`);
});

test('s001_r7_offline_run_is_the_full_test_run', () => {
  // test:offline runs npm test itself, so the two cannot drift apart; the
  // only difference is that Cargo stays offline.
  expect(scripts['test:offline']).toBe('node scripts/test-offline.mjs');
  const command = offlineCommand({ npm_execpath: '/npm/bin/npm-cli.js', PATH: 'x' });
  expect(command.args).toEqual(['/npm/bin/npm-cli.js', 'test']);
  expect(command.env).toEqual({ npm_execpath: '/npm/bin/npm-cli.js', PATH: 'x', CARGO_NET_OFFLINE: 'true' });
  // Run outside npm: npm is found on the search path.
  const direct = offlineCommand({ PATH: 'x' });
  expect([direct.command, ...direct.args]).toEqual(['npm', 'test']);
  expect(direct.env.CARGO_NET_OFFLINE).toBe('true');
});

test('s001_r5_release_build_ships_no_source_maps', () => {
  // D-034: the maps are read by the licence check, then removed before Tauri
  // embeds dist/ in the executable.
  expect(viteConfig.build?.sourcemap).toBe('hidden');
  const dist = mkdtempSync(join(tmpdir(), 'mediapp-maps-'));
  try {
    mkdirSync(join(dist, 'assets', 'deep'), { recursive: true });
    for (const file of [
      'index.html',
      'assets/a.js',
      'assets/a.js.map',
      'assets/b.css.map',
      'assets/deep/c.js.map',
      'assets/map.txt',
    ]) {
      writeFileSync(join(dist, file), 'x');
    }
    expect(removeSourceMaps(dist).sort()).toEqual(['assets/a.js.map', 'assets/b.css.map', 'assets/deep/c.js.map']);
    expect(readdirSync(dist, { recursive: true }).map(String).sort()).toEqual([
      'assets',
      join('assets', 'a.js'),
      join('assets', 'deep'),
      join('assets', 'map.txt'),
      'index.html',
    ]);
    expect(() => removeSourceMaps(join(dist, 'missing'))).toThrow(/missing/);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});
