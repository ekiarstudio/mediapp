// Tool check (S001-R6): stops setup and names any required tool that is
// missing or too old, with the version it needs. Run it with `npm run doctor`;
// add `--licenses` to also check the tools of the licence command.
//
// The command runner is passed in, so tests can fake each tool's output.

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from './is-main.mjs';

const VERSIONS = JSON.parse(readFileSync(new URL('./tool-versions.json', import.meta.url), 'utf8'));

const VC_TOOLS = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64';
const WIN_SDK = /^Microsoft\.VisualStudio\.Component\.Windows1[01]SDK\./;
const WEBVIEW2_KEY = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
const WEBVIEW2_KEYS = [
  `HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2_KEY}`,
  `HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2_KEY}`,
];
const BLOCKING_POLICIES = new Set(['Restricted', 'AllSigned', 'Undefined']);

// Runs a command and reports whether it could be found at all.
export function runCommand(command, args) {
  const windows = process.platform === 'win32';
  let file = command;
  if (command === 'vswhere') {
    const base = process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)';
    file = join(base, 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  }
  // vswhere lists every package of every instance, which can pass the
  // default 1 MiB output limit on a large Visual Studio install.
  const options = { encoding: 'utf8', windowsHide: true, timeout: 60_000, maxBuffer: 64 * 1024 * 1024 };
  // On Windows npm is a .cmd file, which only a shell can start.
  const viaShell = windows && command === 'npm';
  const result = viaShell
    ? spawnSync([file, ...args].join(' '), { ...options, shell: true })
    : spawnSync(file, args, options);
  if (result.error) {
    return { found: false, code: null, stdout: '', stderr: result.error.message };
  }
  if (viaShell && result.status === 9009) {
    return { found: false, code: result.status, stdout: '', stderr: result.stderr };
  }
  return {
    found: true,
    code: result.status,
    stdout: result.stdout ?? '',
    stderr: result.stderr ?? '',
  };
}

// Compares two dotted versions; missing parts count as 0.
export function compareVersions(a, b) {
  const pa = a.split('.').map(Number);
  const pb = b.split('.').map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return Math.sign(diff);
  }
  return 0;
}

// Checks a version against a range such as ">=24.15.0 <25 || >=26.0.0".
export function satisfies(version, range) {
  return range.split('||').some((alternative) =>
    alternative
      .trim()
      .split(/\s+/)
      .every((comparator) => {
        const match = /^(>=|<=|>|<|=)?(\d+(?:\.\d+){0,2})$/.exec(comparator);
        if (!match) throw new Error(`unsupported version range part: ${comparator}`);
        const order = compareVersions(version, match[2]);
        switch (match[1] ?? '=') {
          case '>=':
            return order >= 0;
          case '<=':
            return order <= 0;
          case '>':
            return order > 0;
          case '<':
            return order < 0;
          default:
            return order === 0;
        }
      }),
  );
}

function firstVersion(text) {
  return /\d+\.\d+(?:\.\d+)?/.exec(text)?.[0] ?? null;
}

function orLater(minimum) {
  return minimum ? `${minimum} or later` : 'any version';
}

// Reads a tool's version. Returns null when the tool cannot be run.
function versionOf(run, command, args) {
  const result = run(command, args);
  if (!result.found || result.code !== 0) return null;
  return firstVersion(result.stdout) ?? null;
}

function checkMinimum(run, { name, command, args, minimum, hint }) {
  const version = versionOf(run, command, args);
  if (version === null) return { name, status: 'missing', needs: orLater(minimum), hint };
  if (minimum && compareVersions(version, minimum) < 0) {
    return { name, status: 'old', found: version, needs: orLater(minimum), hint };
  }
  return { name, status: 'ok', found: version, needs: orLater(minimum) };
}

function checkNode(run) {
  const { range, needs } = VERSIONS.node;
  const hint = 'Install it from https://nodejs.org';
  const version = versionOf(run, 'node', ['--version']);
  if (version === null) return { name: 'Node.js', status: 'missing', needs, hint };
  if (!satisfies(version, range)) {
    // Below every allowed version is "too old"; a gap such as 25 is "wrong".
    const lowest = /\d+(?:\.\d+){0,2}/.exec(range)[0];
    const status = compareVersions(version, lowest) < 0 ? 'old' : 'wrong';
    return { name: 'Node.js', status, found: version, needs, hint };
  }
  return { name: 'Node.js', status: 'ok', found: version, needs };
}

function checkRustHost(run) {
  const needs = VERSIONS.rustHost;
  const name = 'Rust host';
  const hint = `Run: rustup default stable-${needs}`;
  const result = run('rustc', ['-vV']);
  const host = result.found && result.code === 0 ? /^host:\s*(\S+)/m.exec(result.stdout)?.[1] : null;
  if (!host) return { name, status: 'missing', needs, hint };
  if (host !== needs) return { name, status: 'wrong', found: host, needs, hint };
  return { name, status: 'ok', found: host, needs };
}

function checkBuildTools(run) {
  const { minimumMajor, needs } = VERSIONS.buildTools;
  const name = 'Microsoft C++ build tools';
  const hint =
    'Install Visual Studio Build Tools with "Desktop development with C++": https://visualstudio.microsoft.com/downloads/';
  // Every instance, not only the newest: Build Tools with the C++ tools may
  // sit beside a newer Visual Studio installed without them.
  const result = run('vswhere', ['-products', '*', '-format', 'json', '-utf8', '-include', 'packages']);
  let installs = [];
  if (result.found && result.code === 0) {
    try {
      installs = JSON.parse(result.stdout);
    } catch {
      installs = [];
    }
  }
  const withCpp = installs.filter((install) => (install.packages ?? []).some((pkg) => pkg.id === VC_TOOLS));
  if (withCpp.length === 0) {
    const found = installs[0]?.installationVersion;
    return { name, status: 'missing', found, needs: `${needs}, with the C++ tools`, hint };
  }
  const newest = withCpp.map((install) => install.installationVersion).sort((a, b) => compareVersions(b, a))[0];
  if (Number(newest.split('.')[0]) < minimumMajor) {
    return { name, status: 'old', found: newest, needs, hint };
  }
  const install = withCpp.find((candidate) => candidate.installationVersion === newest);
  if (!install.packages.some((pkg) => WIN_SDK.test(pkg.id))) {
    return {
      name: 'Windows SDK (part of the C++ build tools)',
      status: 'missing',
      needs: 'a Windows 10 or 11 SDK',
      hint: 'Add a Windows SDK in the Visual Studio Installer',
    };
  }
  return { name, status: 'ok', found: newest, needs };
}

function checkWebView2(run) {
  const name = 'WebView2 Runtime';
  const hint = 'Install it from https://developer.microsoft.com/microsoft-edge/webview2/';
  for (const key of WEBVIEW2_KEYS) {
    const result = run('reg', ['query', key, '/v', 'pv']);
    if (!result.found || result.code !== 0) continue;
    const version = /\bpv\s+REG_SZ\s+(\S+)/.exec(result.stdout)?.[1];
    if (version && version !== '0.0.0.0') return { name, status: 'ok', found: version, needs: 'any version' };
  }
  return { name, status: 'missing', needs: 'any version', hint };
}

function checkPowerShell(run) {
  const result = run('powershell', ['-NoProfile', '-NonInteractive', '-Command', 'Get-ExecutionPolicy']);
  if (!result.found || result.code !== 0) return null;
  const policy = result.stdout.trim();
  if (!BLOCKING_POLICIES.has(policy)) return null;
  return {
    name: 'PowerShell',
    status: 'note',
    found: policy,
    message:
      `PowerShell's script policy (${policy}) blocks "npm" there. Either run npm ` +
      'commands in the Command Prompt (cmd.exe), or run this once in PowerShell: ' +
      'Set-ExecutionPolicy -Scope CurrentUser RemoteSigned. ' +
      'This check changes nothing by itself.',
  };
}

// Checks every tool the setup needs. Returns { ok, results }.
export function checkTools({ run = runCommand, platform = process.platform, licenses = false } = {}) {
  const windows = platform === 'win32';
  const results = [
    checkMinimum(run, {
      name: 'Git',
      command: 'git',
      args: ['--version'],
      minimum: VERSIONS.git.minimum,
      hint: 'Install it from https://git-scm.com',
    }),
    checkNode(run),
    checkMinimum(run, {
      name: 'npm',
      command: 'npm',
      args: ['--version'],
      minimum: VERSIONS.npm.minimum,
      hint: 'It comes with Node.js; reinstall Node.js',
    }),
  ];
  const rustup = checkMinimum(run, {
    name: 'rustup',
    command: 'rustup',
    args: ['--version'],
    minimum: VERSIONS.rustup.minimum,
    hint: 'Install it from https://rustup.rs',
  });
  results.push(rustup);
  if (windows) {
    if (rustup.status === 'ok') results.push(checkRustHost(run));
    results.push(checkBuildTools(run), checkWebView2(run));
  }
  if (licenses) {
    results.push(
      checkMinimum(run, {
        name: 'cargo-deny',
        command: 'cargo',
        args: ['deny', '--version'],
        minimum: VERSIONS.cargoDeny.minimum,
        hint: `Run: cargo install cargo-deny@${VERSIONS.cargoDeny.minimum} --locked`,
      }),
    );
  }
  if (windows) {
    const note = checkPowerShell(run);
    if (note) results.push(note);
  }
  const ok = results.every((result) => result.status === 'ok' || result.status === 'note');
  return { ok, results };
}

const LABELS = { ok: 'ok', missing: 'MISSING', old: 'TOO OLD', wrong: 'WRONG', note: 'NOTE' };

function describeResult(result) {
  switch (result.status) {
    case 'ok':
      return `${result.name} ${result.found} (needs ${result.needs})`;
    case 'note':
      return result.message;
    case 'missing':
      return (
        `${result.name}: missing${result.found ? ` (found ${result.found})` : ''}. ` +
        `Needs ${result.needs}. ${result.hint}`
      );
    default:
      return `${result.name} ${result.found}. Needs ${result.needs}. ${result.hint}`;
  }
}

export function formatReport({ ok, results }) {
  const lines = ['Tool check'];
  for (const result of results) {
    lines.push(`  ${LABELS[result.status].padEnd(8)} ${describeResult(result)}`);
  }
  lines.push(
    ok
      ? 'All required tools are present.'
      : 'Setup cannot continue until the tools marked above are installed or updated.',
  );
  return lines.join('\n');
}

if (isMain(import.meta)) {
  const result = checkTools({ licenses: process.argv.includes('--licenses') });
  console.log(formatReport(result));
  // The pinned FFmpeg build (S005-R2) is fetched by the setup after the npm
  // packages, so here it is only reported, never a reason to stop. Before
  // npm ci, the script cannot load and nothing is said.
  try {
    const { ffmpegStatus } = await import('./ffmpeg.mjs');
    const status = ffmpegStatus();
    if (status === 'missing') console.log('  NOTE     FFmpeg is not fetched yet. Run: node scripts/ffmpeg.mjs');
    if (status === 'differs')
      console.log('  NOTE     FFmpeg in third_party/ffmpeg differs from its record. Run: node scripts/ffmpeg.mjs');
  } catch {
    // smol-toml is not installed yet.
  }
  process.exitCode = result.ok ? 0 : 1;
}
