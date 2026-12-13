import { describe, expect, test } from 'vitest';
import { checkTools, formatReport } from '../../scripts/doctor.mjs';

const VC_TOOLS = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64';
const WIN_SDK = 'Microsoft.VisualStudio.Component.Windows11SDK.26100';

function vswhereOutput(version, packages = [VC_TOOLS, WIN_SDK]) {
  return JSON.stringify([{ installationVersion: version, packages: packages.map((id) => ({ id })) }]);
}

// Output of each tool on a Windows 11 machine that has everything.
function healthyOutputs() {
  return {
    git: 'git version 2.54.0.windows.1\n',
    node: 'v24.15.0\n',
    npm: '11.12.1\n',
    rustup: 'rustup 1.29.0 (28d1352db 2026-03-05)\n',
    rustc: 'rustc 1.100.1 (abc 2026-11-20)\nbinary: rustc\nhost: x86_64-pc-windows-msvc\nrelease: 1.100.1\n',
    cargo: 'cargo-deny 0.22.3\n',
    vswhere: vswhereOutput('17.14.36000.0'),
    reg: '\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\r\n    pv    REG_SZ    131.0.2903.70\r\n',
    powershell: 'RemoteSigned\r\n',
  };
}

// A command runner that answers from a table. A tool set to null is missing.
function fakeRunner(overrides = {}) {
  const outputs = { ...healthyOutputs(), ...overrides };
  return (command) => {
    const stdout = outputs[command];
    if (stdout === undefined) throw new Error(`unexpected command: ${command}`);
    if (stdout === null) return { found: false, code: null, stdout: '', stderr: '' };
    return { found: true, code: 0, stdout, stderr: '' };
  };
}

function check(overrides, options = {}) {
  const result = checkTools({ run: fakeRunner(overrides), platform: 'win32', ...options });
  return { ...result, report: formatReport(result) };
}

describe('tool check', () => {
  test('s001_r6_missing_tool_is_named', () => {
    const healthy = check({});
    expect(healthy.ok, healthy.report).toBe(true);

    const noRust = check({ rustup: null, rustc: null });
    expect(noRust.ok).toBe(false);
    expect(noRust.report).toMatch(/rustup/);
    expect(noRust.report).toMatch(/missing/i);

    const noGit = check({ git: null });
    expect(noGit.ok).toBe(false);
    expect(noGit.report).toMatch(/Git.*missing.*2\.40/is);

    const noBuildTools = check({ vswhere: null });
    expect(noBuildTools.ok).toBe(false);
    expect(noBuildTools.report).toMatch(/C\+\+ build tools.*missing/is);

    const noSdk = check({ vswhere: vswhereOutput('17.14.36000.0', [VC_TOOLS]) });
    expect(noSdk.ok).toBe(false);
    expect(noSdk.report).toMatch(/Windows SDK/);

    const noWebView = check({ reg: null });
    expect(noWebView.ok).toBe(false);
    expect(noWebView.report).toMatch(/WebView2.*missing/is);
  });

  test('s001_r6_build_tools_found_beside_newer_visual_studio', () => {
    // vswhere answers as it does: with -latest, only the newest instance.
    const instances = [
      { installationVersion: '18.1.11000.0', packages: [{ id: 'Microsoft.VisualStudio.Component.CoreEditor' }] },
      { installationVersion: '17.14.36000.0', packages: [{ id: VC_TOOLS }, { id: WIN_SDK }] },
    ];
    const healthy = fakeRunner();
    const run = (command, args) =>
      command === 'vswhere'
        ? {
            found: true,
            code: 0,
            stdout: JSON.stringify(args.includes('-latest') ? [instances[0]] : instances),
            stderr: '',
          }
        : healthy(command, args);
    const result = checkTools({ run, platform: 'win32' });
    expect(result.results.find((tool) => tool.name === 'Microsoft C++ build tools')).toMatchObject({
      status: 'ok',
      found: '17.14.36000.0',
    });
    expect(result.ok).toBe(true);
  });

  test('s001_r6_old_tool_is_named_with_minimum', () => {
    const oldGit = check({ git: 'git version 2.39.1\n' });
    expect(oldGit.ok).toBe(false);
    expect(oldGit.report).toMatch(/Git.*2\.39\.1.*2\.40/is);

    const oldBuildTools = check({ vswhere: vswhereOutput('16.11.5') });
    expect(oldBuildTools.ok).toBe(false);
    expect(oldBuildTools.report).toMatch(/C\+\+ build tools.*16\.11\.5.*2022/is);

    // cargo-deny is checked only when the licence command asks for it.
    const oldDeny = { cargo: 'cargo-deny 0.21.0\n' };
    expect(check(oldDeny).ok).toBe(true);
    const withLicenses = check(oldDeny, { licenses: true });
    expect(withLicenses.ok).toBe(false);
    expect(withLicenses.report).toMatch(/cargo-deny.*0\.21\.0.*0\.22\.3/is);
  });

  test('s001_r6_node_25_is_refused', () => {
    const node25 = check({ node: 'v25.2.0\n' });
    expect(node25.ok).toBe(false);
    expect(node25.report).toMatch(/WRONG\s+Node\.js 25\.2\.0/);
    expect(check({ node: 'v22.15.1\n' }).report).toMatch(/TOO OLD\s+Node\.js 22\.15\.1/);
    expect(node25.report).toMatch(/24\.15/);
    expect(node25.report).toMatch(/26/);

    expect(check({ node: 'v24.14.1\n' }).ok).toBe(false);
    expect(check({ node: 'v22.15.1\n' }).ok).toBe(false);
    expect(check({ node: 'v24.15.0\n' }).ok).toBe(true);
    expect(check({ node: 'v26.1.0\n' }).ok).toBe(true);
  });

  test('s001_r6_wrong_rust_host_is_named', () => {
    const gnu = check({
      rustc: 'rustc 1.100.1\nhost: x86_64-pc-windows-gnu\nrelease: 1.100.1\n',
    });
    expect(gnu.ok).toBe(false);
    expect(gnu.report).toMatch(/x86_64-pc-windows-gnu/);
    expect(gnu.report).toMatch(/x86_64-pc-windows-msvc/);
  });

  test('s001_r6_blocked_powershell_policy_is_explained', () => {
    for (const policy of ['Restricted', 'AllSigned', 'Undefined']) {
      const blocked = check({ powershell: `${policy}\r\n` });
      // The policy does not stop setup: the Command Prompt still works.
      expect(blocked.ok, policy).toBe(true);
      expect(blocked.report).toMatch(/Command Prompt/);
      expect(blocked.report).toContain('Set-ExecutionPolicy -Scope CurrentUser RemoteSigned');
    }
    expect(check({}).report).not.toContain('Set-ExecutionPolicy');
  });
});
