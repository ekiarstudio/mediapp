import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from 'vitest';

const root = join(import.meta.dirname, '..', '..');
const setupPath = join(root, 'setup.cmd');
const setup = readFileSync(setupPath, 'utf8');
const versions = JSON.parse(readFileSync(join(root, 'scripts', 'tool-versions.json'), 'utf8'));

// The value setup.cmd gives a variable with `set NAME=value` or
// `set "NAME=value"`.
function variable(name: string) {
  const match = new RegExp(`^set "?${name}=(.*?)"?\\r?$`, 'm').exec(setup);
  if (!match) throw new Error(`setup.cmd does not set ${name}`);
  return match[1];
}

// Runs setup.cmd the way a launcher does: Explorer on a double-click
// (cmd /c ""path" ") or GitHub Actions with shell: cmd (CALL "path"), with
// the given search path and one key waiting on input.
function launch(args: string[], folder: string) {
  const systemRoot = process.env.SystemRoot ?? 'C:\\Windows';
  return spawnSync('cmd.exe', args, {
    encoding: 'utf8',
    input: 'x\r\n',
    windowsVerbatimArguments: true,
    env: { SystemRoot: systemRoot, PATHEXT: '.COM;.EXE;.BAT;.CMD', PATH: `${folder};${systemRoot}\\System32` },
  });
}

// Runs setup.cmd with a search path that holds only the given folder and
// Windows itself, so no real Node, npm or Cargo can be found.
function runSetup(folder: string) {
  const systemRoot = process.env.SystemRoot ?? 'C:\\Windows';
  return spawnSync(process.env.ComSpec ?? 'cmd.exe', ['/d', '/c', setupPath], {
    encoding: 'utf8',
    env: {
      SystemRoot: systemRoot,
      ComSpec: process.env.ComSpec ?? `${systemRoot}\\System32\\cmd.exe`,
      PATHEXT: '.COM;.EXE;.BAT;.CMD',
      PATH: `${folder};${systemRoot}\\System32`,
    },
  });
}

// It starts the Command Prompt about ten times, slow on a busy computer.
test('s001_r6_setup_without_node_names_node', { timeout: 30_000 }, (context) => {
  if (process.platform !== 'win32') context.skip('setup.cmd runs on Windows only');
  const folder = mkdtempSync(join(tmpdir(), 'mediapp-setup-'));
  try {
    const missing = runSetup(folder);
    expect(missing.status).toBe(1);
    expect(missing.stdout).toContain(`MISSING  Node.js. Needs ${versions.node.needs}.`);

    // A fake node that reports an old version, then version 25.
    const fake = join(folder, 'node.cmd');
    writeFileSync(fake, '@echo v22.15.1\r\n');
    const old = runSetup(folder);
    expect(old.status).toBe(1);
    expect(old.stdout).toContain(`TOO OLD  Node.js 22.15. Needs ${versions.node.needs}.`);

    writeFileSync(fake, '@echo v25.2.0\r\n');
    const unsupported = runSetup(folder);
    expect(unsupported.status).toBe(1);
    expect(unsupported.stdout).toContain('Node.js 25.2 is not supported.');

    // The edges of the range: 24.14 is too old, 24.15 and 26.0 pass the Node
    // check (and then stop at npm, which this search path does not have).
    const refused = [missing, old, unsupported];
    writeFileSync(fake, '@echo v24.14.0\r\n');
    const below = runSetup(folder);
    expect(below.stdout).toContain(`TOO OLD  Node.js 24.14. Needs ${versions.node.needs}.`);
    refused.push(below);
    for (const version of ['v24.15.0', 'v26.0.0']) {
      writeFileSync(fake, `@echo ${version}\r\n`);
      const passed = runSetup(folder);
      expect(passed.stdout, version).toContain('Checking the other tools');
      expect(passed.stdout, version).not.toMatch(/MISSING  Node|TOO OLD  Node|WRONG    Node/);
      expect(passed.status, version).toBe(1);
    }

    // Output that is not a version number is named as such, never compared.
    for (const output of ['unknown', 'v24', 'vX.1.0']) {
      writeFileSync(fake, `@echo ${output}\r\n`);
      const odd = runSetup(folder);
      expect(odd.status, output).toBe(1);
      refused.push(odd);
      if (output === 'v24') expect(odd.stdout).toContain('TOO OLD  Node.js 24.0.');
      else expect(odd.stdout, output).toContain('did not print a version number');
    }

    // A double-click waits for a key, so the message stays readable; CI does
    // not wait. Both keep the exit code.
    rmSync(fake);
    const clicked = launch(['/c', `""${setupPath}" "`], folder);
    expect(clicked.status).toBe(1);
    expect(clicked.stdout).toContain('MISSING  Node.js');
    expect(clicked.stdout.trimEnd().split(/\r?\n/).at(-1)).toMatch(/\.\s*\.\s*\.$/);
    const ci = launch(['/D', '/E:ON', '/V:OFF', '/S', '/C', `"CALL "${setupPath}""`], folder);
    expect(ci.status).toBe(1);
    expect(ci.stdout.trimEnd().split(/\r?\n/).at(-1)).toBe('Setup cannot continue until Node.js is installed.');

    // Nothing after the Node check ran when Node was refused.
    for (const result of refused) {
      expect(result.status).toBe(1);
      expect(result.stdout).not.toContain('Checking the other tools');
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test('s001_r6_setup_node_minimum_matches_tool_versions', () => {
  // ">=24.15.0 <25 || >=26.0.0": the supported line, its minimum minor, and
  // the first major after the unsupported one.
  const range = /^>=(\d+)\.(\d+)\.0 <(\d+) \|\| >=(\d+)\.0\.0$/.exec(versions.node.range);
  expect(range).not.toBeNull();
  const [, line, lineMinor, below, next] = range!;
  expect(Number(below)).toBe(Number(line) + 1);
  expect(variable('NODE_LINE')).toBe(line);
  expect(variable('NODE_LINE_MINOR')).toBe(lineMinor);
  expect(variable('NODE_NEXT')).toBe(next);
  expect(variable('NODE_NEEDS')).toBe(versions.node.needs);
  // Batch files keep CRLF line endings (.gitattributes).
  expect(setup).toMatch(/\r\n/);
  expect(setup.replace(/\r\n/g, '')).not.toContain('\n');
});

test('s001_r7_offline_run_is_the_full_test_run', () => {
  // Setup fetches everything the tests need, in this order, and stops at the
  // first failure: the pinned compiler (rustup reads rust-toolchain.toml),
  // the tool check, the npm packages, every crate, and the interface build.
  const steps = [
    'rustup toolchain install',
    'call node scripts\\doctor.mjs',
    'call npm ci',
    'cargo fetch --locked',
    'call npm run interface:build',
  ];
  const lines = setup.split(/\r?\n/);
  const positions = steps.map((step) => lines.indexOf(step));
  expect(positions.every((position) => position > 0)).toBe(true);
  expect([...positions].sort((a, b) => a - b)).toEqual(positions);
  for (const position of positions) expect(lines[position + 1]).toBe('if errorlevel 1 goto failed');
  // Success is the only path that sets exit code 0.
  expect(lines.filter((line) => line === 'set CODE=0')).toHaveLength(1);
  expect(lines.at(-2)).toBe('endlocal & exit /b %CODE%');
});
