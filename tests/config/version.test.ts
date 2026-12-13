import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { parse } from 'smol-toml';
import { expect, test } from 'vitest';

const root = join(import.meta.dirname, '..', '..');
const readToml = (path: string) => parse(readFileSync(path, 'utf8')) as Record<string, any>;
const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

// The workspace members as Cargo itself sees them: listed and glob members,
// path dependencies inside the workspace, and exclude rules.
function cargoMembers(): { name: string; version: string; manifest: string }[] {
  const result = spawnSync('cargo', ['metadata', '--no-deps', '--offline', '--format-version', '1'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error || result.status !== 0) {
    throw new Error(
      `cargo metadata failed (is Rust installed? run npm run doctor): ${result.stderr || result.error?.message}`,
    );
  }
  const metadata = JSON.parse(result.stdout);
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((pkg: any) => members.has(pkg.id))
    .map((pkg: any) => ({ name: pkg.name, version: pkg.version, manifest: pkg.manifest_path }));
}

test('s001_r3_single_version_source', () => {
  // The version is written once, in the root Cargo.toml.
  const workspace = readToml(join(root, 'Cargo.toml'));
  const version = workspace.workspace?.package?.version;
  expect(version, 'root Cargo.toml must set [workspace.package] version').toMatch(SEMVER);
  expect(workspace.package, 'the root Cargo.toml is a virtual manifest').toBeUndefined();

  // Every crate in the workspace inherits it.
  const members = cargoMembers();
  expect(members.map((member) => member.name)).toContain('mediapp');
  for (const member of members) {
    const where = relative(root, member.manifest);
    expect(readToml(member.manifest).package?.version, `${where} must use version.workspace = true`).toEqual({
      workspace: true,
    });
    expect(member.version, where).toBe(version);
  }

  // Tauri takes the crate version because none of its config files has one.
  // Tauri merges tauri.conf.json with Tauri.toml, tauri.conf.json5 and the
  // platform files (tauri.windows.conf.json and so on).
  const tauriConfigs = readdirSync(join(root, 'src-tauri')).filter((name) =>
    /^(tauri(\.[a-z]+)?\.conf\.json5?|Tauri(\.[a-z]+)?\.toml)$/i.test(name),
  );
  expect(tauriConfigs).toContain('tauri.conf.json');
  for (const name of tauriConfigs) {
    const text = readFileSync(join(root, 'src-tauri', name), 'utf8');
    if (name.endsWith('.json')) {
      expect(JSON.parse(text), name).not.toHaveProperty('version');
    } else {
      expect(text, name).not.toMatch(/^\s*["']?version["']?\s*[:=]/m);
    }
  }

  // The npm package is a fixed placeholder, never the app's version.
  const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  expect(pkg.version).toBe('0.0.0');
  expect(pkg.private).toBe(true);
});
