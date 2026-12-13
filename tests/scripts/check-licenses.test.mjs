import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, test } from 'vitest';
import {
  bundledPackageProblems,
  checkNpmLock,
  packageKeysFromSources,
  parseLicence,
  readDecisions,
  sourceMapSources,
} from '../../scripts/check-licenses.mjs';

const root = join(import.meta.dirname, '..', '..');

const BASE = {
  shipped: ['MIT', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'ISC', 'BSD-3-Clause'],
  buildOnlyExtra: ['MPL-2.0', 'CC-BY-4.0'],
  perPackageOnly: [
    'MPL-2.0',
    'LGPL-3.0-or-later',
    'GPL-2.0-or-later',
    'GPL-3.0-only',
    'GPL-3.0-or-later',
    'AGPL-3.0-only',
  ],
  never: ['GPL-2.0-only', 'EPL-2.0', 'CDDL-1.0', 'SSPL-1.0', 'UNLICENSED'],
  exceptions: { npm: [], rust: [] },
  clarifications: { npm: [], rust: [] },
};

// Keys with a "/" that do not start with "@" are full lock-file paths; any
// other key is a top-level package name.
function lockWith(packages, rootFields = {}) {
  const entries = { '': { name: 'mediapp', version: '0.0.0', license: 'GPL-3.0-or-later', ...rootFields } };
  for (const [path, fields] of Object.entries(packages)) {
    const key = path.includes('/') && !path.startsWith('@') ? path : `node_modules/${path}`;
    entries[key] = { version: '1.0.0', ...fields };
  }
  return { lockfileVersion: 3, packages: entries };
}

function check(packages, config = {}) {
  return checkNpmLock(lockWith(packages), { ...BASE, ...config });
}

const named = (problems) => problems.map((problem) => problem.package);
const exceptions = (...npm) => ({ exceptions: { npm, rust: [] } });
const clarifications = (...npm) => ({ clarifications: { npm, rust: [] } });

describe('npm licence gate', () => {
  test('s001_r17_disallowed_licence_fails', () => {
    const problems = check({
      fine: { license: 'MIT' },
      gpl2: { license: 'GPL-2.0-only' },
      agpl: { license: 'AGPL-3.0-only' },
      closed: { license: 'UNLICENSED' },
      'node_modules/nested/node_modules/@scope/deep': { license: 'EPL-2.0' },
    });
    expect(named(problems).sort()).toEqual(['@scope/deep', 'agpl', 'closed', 'gpl2']);
    const gpl2 = problems.find((problem) => problem.package === 'gpl2');
    expect(gpl2.message).toContain('gpl2@1.0.0');
    expect(gpl2.message).toContain('GPL-2.0-only');
  });

  test('s001_r17_missing_licence_fails', () => {
    const problems = check({
      bare: {},
      empty: { license: '' },
      // The old "licenses" array and object forms are not a stated licence.
      old: { licenses: [{ type: 'MIT' }] },
      object: { license: { type: 'MIT' } },
    });
    expect(named(problems).sort()).toEqual(['bare', 'empty', 'object', 'old']);
    expect(problems[0].message).toMatch(/no licence/i);
  });

  test('s001_r17_or_expression_passes_if_one_allowed', () => {
    expect(check({ a: { license: '(GPL-2.0-only OR MIT)' } })).toEqual([]);
    expect(check({ a: { license: 'MIT OR Apache-2.0' } })).toEqual([]);
    expect(named(check({ a: { license: 'GPL-2.0-only OR AGPL-3.0-only' } }))).toEqual(['a']);
  });

  test('s001_r17_and_expression_needs_every_part', () => {
    expect(check({ a: { license: 'MIT AND Apache-2.0' } })).toEqual([]);
    expect(named(check({ a: { license: 'MIT AND GPL-2.0-only' } }))).toEqual(['a']);
    // WITH is one unit; brackets are followed; AND binds tighter than OR.
    expect(check({ a: { license: 'Apache-2.0 WITH LLVM-exception' } })).toEqual([]);
    expect(named(check({ a: { license: 'MIT WITH LLVM-exception' } }))).toEqual(['a']);
    expect(check({ a: { license: '(MIT OR GPL-2.0-only) AND (ISC OR AGPL-3.0-only)' } })).toEqual([]);
    expect(check({ a: { license: 'GPL-2.0-only AND AGPL-3.0-only OR MIT' } })).toEqual([]);
    expect(named(check({ a: { license: 'MIT AND (GPL-2.0-only OR AGPL-3.0-only)' } }))).toEqual(['a']);
  });

  test('s001_r17_unreadable_licence_fails', () => {
    for (const text of [
      'SEE LICENSE IN LICENSE.md',
      'BSD*',
      'MIT OR',
      '(MIT',
      'MIT)',
      'Custom: https://example.com',
      // Operators are upper case only.
      'MIT and ISC',
      'MIT Or ISC',
    ]) {
      expect(parseLicence(text).error, text).toBeTruthy();
      const problems = check({ odd: { license: text } });
      expect(named(problems), text).toEqual(['odd']);
      expect(problems[0].message, text).toMatch(/not a valid licence expression/i);
    }
    // A deprecated identifier fails until it is clarified for that package.
    expect(named(check({ old: { license: 'GPL-3.0' } }))).toEqual(['old']);

    // A lock file the check cannot read fails instead of passing empty.
    for (const lock of [
      {},
      { lockfileVersion: 1, dependencies: { x: { version: '1.0.0' } } },
      { lockfileVersion: 3 },
      null,
    ]) {
      const problems = checkNpmLock(lock, BASE);
      expect(problems, JSON.stringify(lock)).toHaveLength(1);
      expect(problems[0].package).toBe('(package-lock.json)');
    }
  });

  test('s001_r17_clarification_is_per_version_and_stated_text', () => {
    const odd = {
      name: 'odd',
      version: '1.0.0',
      stated: 'SEE LICENSE IN LICENSE.md',
      licence: 'MIT',
      reason: 'LICENSE.md is the MIT text.',
    };
    expect(check({ odd: { license: 'SEE LICENSE IN LICENSE.md' } }, clarifications(odd))).toEqual([]);
    // Another version, or a changed stated text, is not covered: the package
    // fails and the clarification is reported as unused.
    for (const fields of [{ license: 'SEE LICENSE IN LICENSE.md', version: '2.0.0' }, { license: 'SSPL-1.0' }]) {
      const problems = check({ odd: fields }, clarifications(odd));
      expect(named(problems), JSON.stringify(fields)).toEqual(['odd', 'odd']);
      expect(problems[1].message).toMatch(/not used/);
    }
    // A missing licence and a deprecated identifier can be clarified.
    expect(
      check(
        { none: {} },
        clarifications({ name: 'none', version: '1.0.0', stated: '', licence: 'ISC', reason: 'LICENSE file is ISC.' }),
      ),
    ).toEqual([]);
    const deprecated = check(
      { old: { license: 'GPL-3.0' } },
      clarifications({
        name: 'old',
        version: '1.0.0',
        stated: 'GPL-3.0',
        licence: 'GPL-3.0-only',
        reason: 'Deprecated id.',
      }),
    );
    // Clarified to GPL-3.0-only, it still needs a per-package exception.
    expect(deprecated).toHaveLength(1);
    expect(deprecated[0].message).toContain('"GPL-3.0-only"');
    // The clarified licence is still checked against the lists.
    expect(
      named(
        check(
          { none: {} },
          clarifications({ name: 'none', version: '1.0.0', stated: '', licence: 'SSPL-1.0', reason: 'r' }),
        ),
      ),
    ).toEqual(['none']);
    // Respelling a listed licence (case, a deprecated identifier) into the
    // same licence is allowed.
    expect(
      check(
        { lower: { license: 'mit' } },
        clarifications({ name: 'lower', version: '1.0.0', stated: 'mit', licence: 'MIT', reason: 'Case.' }),
      ),
    ).toEqual([]);
    // Text naming a family may be read as a licence of that family, which is
    // then checked like any other (lists and exceptions).
    expect(
      check(
        { m: { license: 'MPL 2.0', dev: true } },
        clarifications({ name: 'm', version: '1.0.0', stated: 'MPL 2.0', licence: 'MPL-2.0', reason: 'MPL text.' }),
      ),
    ).toEqual([]);
    const gplv3 = clarifications({
      name: 'g',
      version: '1.0.0',
      stated: 'GPLv3',
      licence: 'GPL-3.0-only',
      reason: 'GPL v3 text.',
    });
    expect(named(check({ g: { license: 'GPLv3' } }, gplv3))).toEqual(['g']);
    expect(
      check(
        { g: { license: 'GPLv3' } },
        { ...gplv3, ...exceptions({ name: 'g', licence: 'GPL-3.0-only', reason: 'D-028' }) },
      ),
    ).toEqual([]);
    // Never a way to relabel a licence on the never list inside its family,
    // nor to change the version the text names, nor to read Affero as GPL.
    for (const [stated, licence] of [
      ['GPL-2.0-only', 'GPL-2.0-or-later'],
      ['GPL-2.0', 'GPL-3.0-or-later'],
      ['MIT AND GPL-2.0-only', 'MIT AND GPL-2.0-or-later'],
      ['GPL-2.0-only WITH Classpath-exception-2.0', 'GPL-2.0-or-later WITH Classpath-exception-2.0'],
      ['GPLv2', 'GPL-3.0-only'],
      ['Affero GPL v3', 'GPL-3.0-only'],
    ]) {
      const relabel = clarifications({ name: 'n', version: '1.0.0', stated, licence, reason: 'Relabel.' });
      const allow = exceptions({
        name: 'n',
        licence: licence.replace(/^MIT AND /, '').replace(/ WITH .*$/, ''),
        reason: 'D-028',
      });
      const problems = check({ n: { license: stated } }, { ...relabel, ...allow });
      expect(
        problems.some((problem) => /replaces/.test(problem.message)),
        stated,
      ).toBe(true);
    }
    // A clarification may not replace a licence the lists name, however it
    // is spelled, needs an exact version and the stated text, and needs a
    // reason.
    for (const stated of [
      'gpl-2.0-only',
      'GPL-2.0-ONLY',
      'sspl-1.0',
      'GPL-2.0',
      'AGPL-3.0',
      'SSPL',
      'GPLv2',
      'GPL-2.0-only.',
      'GPL-2.0-only;',
      '(GPL-2.0-only',
      'GPL-2.0-only OR',
      'LicenseRef-GPL-2.0-only',
      'mit',
      // Families written out in full.
      'GNU General Public License v2',
      'GNU Affero General Public License',
      'GNU Lesser General Public License',
      'Server Side Public License',
      'Eclipse Public License 2.0',
      'Mozilla Public License 2.0',
      'Common Development and Distribution License',
    ]) {
      const problems = check(
        { z: { license: stated } },
        clarifications({ name: 'z', version: '1.0.0', stated, licence: stated === 'mit' ? 'ISC' : 'MIT', reason: 'r' }),
      );
      expect(
        problems.some((problem) => /clarification/.test(problem.message)),
        stated,
      ).toBe(true);
    }
    for (const bad of [
      { name: 'gpl2', version: '1.0.0', stated: 'GPL-2.0-only', licence: 'MIT', reason: 'r' },
      { name: 'gpl2', version: '1.0.0', stated: 'MIT OR GPL-2.0-only', licence: 'MIT', reason: 'r' },
      { name: 'gpl2', stated: 'GPL-2.0-only', licence: 'MIT', reason: 'r' },
      { name: 'gpl2', version: '1.0.0', licence: 'MIT', reason: 'r' },
      { name: 'gpl2', version: '1.0.0', stated: 'Custom', licence: 'MIT' },
      { name: 'gpl2', version: '1.0.0', stated: 'Custom', licence: 'not valid!' },
    ]) {
      const problems = check({ gpl2: { license: bad.stated ?? 'GPL-2.0-only' } }, clarifications(bad));
      expect(
        problems.some((problem) => /clarification/.test(problem.message)),
        JSON.stringify(bad),
      ).toBe(true);
      expect(named(problems), JSON.stringify(bad)).toContain('gpl2');
    }
  });

  test('s001_r17_exception_is_per_package', () => {
    const mpl = { name: 'allowed-mpl', licence: 'MPL-2.0', reason: 'Pulled in by Tauri (D-028).' };
    const problems = check(
      { 'allowed-mpl': { license: 'MPL-2.0' }, 'other-mpl': { license: 'MPL-2.0' } },
      exceptions(mpl),
    );
    expect(named(problems)).toEqual(['other-mpl']);
    // An exception may never allow a licence on the "never" list, or one that
    // is not allowed per package.
    for (const licence of ['GPL-2.0-only', 'SSPL-1.0', 'GPL-2.0-only WITH Classpath-exception-2.0']) {
      const bad = check({ gpl2: { license: licence } }, exceptions({ name: 'gpl2', licence, reason: 'D-099' }));
      expect(
        bad.some((problem) => /may not be allowed/.test(problem.message)),
        licence,
      ).toBe(true);
      expect(named(bad), licence).toContain('gpl2');
    }
    // A per-package licence with a WITH exception may be allowed.
    const classpath = 'GPL-2.0-or-later WITH Classpath-exception-2.0';
    expect(
      check({ cp: { license: classpath } }, exceptions({ name: 'cp', licence: classpath, reason: 'D-099' })),
    ).toEqual([]);
    // Every exception names its decision, and that decision exists.
    const noReason = check(
      { 'allowed-mpl': { license: 'MPL-2.0' } },
      exceptions({ name: 'allowed-mpl', licence: 'MPL-2.0', reason: 'Tauri' }),
    );
    expect(noReason.some((problem) => /D-028/.test(problem.message))).toBe(true);
    expect(named(noReason)).toContain('allowed-mpl');
    const decisions = readDecisions(
      [
        '## Decided',
        '### D-007 · AGPL per package',
        '### D-028 · Licence lists',
        '### D-040 · Allow agpl-tool',
        'The owners allow `agpl-tool` under AGPL-3.0-only.',
        '### D-041 · Something else',
        'Mentions agpl-tool without backticks, and the word on.',
        '## Open',
        '### D-042 · Not decided, mentions `agpl-tool`',
      ].join('\n'),
    );
    expect([...decisions.keys()]).toEqual(['D-007', 'D-028', 'D-040', 'D-041']);
    const lockMpl = lockWith({ 'allowed-mpl': { license: 'MPL-2.0' } });
    for (const reason of ['see D-999', 'see D-042']) {
      const missing = checkNpmLock(lockMpl, { ...BASE, ...exceptions({ ...mpl, reason }) }, { decisions });
      expect(
        missing.some((problem) => /not a decided entry/.test(problem.message)),
        reason,
      ).toBe(true);
    }
    expect(checkNpmLock(lockMpl, { ...BASE, ...exceptions(mpl) }, { decisions })).toEqual([]);
    // AGPL needs its own decided entry naming the package, not only the
    // general rules or an unrelated decision.
    const lockAgpl = lockWith({ 'agpl-tool': { license: 'AGPL-3.0-only' } });
    for (const reason of ['D-028, D-007', 'D-041']) {
      const refused = checkNpmLock(
        lockAgpl,
        { ...BASE, ...exceptions({ name: 'agpl-tool', licence: 'AGPL-3.0-only', reason }) },
        { decisions },
      );
      expect(
        refused.some((problem) => /AGPL/.test(problem.message)),
        reason,
      ).toBe(true);
    }
    expect(
      checkNpmLock(
        lockAgpl,
        { ...BASE, ...exceptions({ name: 'agpl-tool', licence: 'AGPL-3.0-only', reason: 'D-040' }) },
        { decisions },
      ),
    ).toEqual([]);
    // A short name found inside other words is not a decision about it.
    const lockOn = lockWith({ on: { license: 'AGPL-3.0-only' } });
    const substring = checkNpmLock(
      lockOn,
      { ...BASE, ...exceptions({ name: 'on', licence: 'AGPL-3.0-only', reason: 'D-041' }) },
      { decisions },
    );
    expect(substring.some((problem) => /AGPL/.test(problem.message))).toBe(true);
    // The real decisions file: decided entries only.
    const real = readDecisions(readFileSync(join(root, 'docs', 'DECISIONS.md'), 'utf8'));
    expect(real.has('D-028')).toBe(true);
    expect(real.has('D-006')).toBe(false);
  });

  test('s001_r17_unused_exception_fails', () => {
    const config = {
      ...exceptions(
        { name: 'absent', licence: 'MPL-2.0', reason: 'D-028: not in the lock file' },
        { name: 'mit-anyway', licence: 'MPL-2.0', reason: 'D-028: not needed, MIT passes' },
        // Two for one package: only the one that is needed counts as used.
        { name: 'two', licence: 'MPL-2.0', reason: 'D-028' },
        { name: 'two', licence: 'GPL-3.0-only', reason: 'D-028' },
      ),
      ...clarifications({
        name: 'ghost',
        version: '1.0.0',
        stated: '',
        licence: 'MIT',
        reason: 'not in the lock file',
      }),
    };
    const problems = check({ 'mit-anyway': { license: 'MIT OR MPL-2.0' }, two: { license: 'MPL-2.0' } }, config);
    expect(named(problems).sort()).toEqual(['absent', 'ghost', 'mit-anyway', 'two']);
    expect(problems.find((problem) => problem.package === 'two').message).toContain('GPL-3.0-only');
    expect(problems.every((problem) => /not used|not needed/.test(problem.message))).toBe(true);
    // When either of two exceptions would do, the less restrictive one is
    // kept, whatever their order.
    for (const order of [
      ['MPL-2.0', 'GPL-3.0-only'],
      ['GPL-3.0-only', 'MPL-2.0'],
    ]) {
      const either = check(
        { e: { license: 'MPL-2.0 OR GPL-3.0-only' } },
        exceptions(...order.map((licence) => ({ name: 'e', licence, reason: 'D-028' }))),
      );
      expect(either, order.join(', ')).toHaveLength(1);
      expect(either[0].message, order.join(', ')).toContain('allowing GPL-3.0-only');
    }
  });

  test('s001_r17_build_only_list_applies_to_dev_packages', () => {
    expect(
      check({ 'dev-mpl': { license: 'MPL-2.0', dev: true }, 'dev-cc': { license: 'CC-BY-4.0', dev: true } }),
    ).toEqual([]);
    expect(named(check({ 'prod-cc': { license: 'CC-BY-4.0' } }))).toEqual(['prod-cc']);
    // devOptional can be installed for a shipped package, so it is shipped.
    expect(named(check({ maybe: { license: 'CC-BY-4.0', devOptional: true } }))).toEqual(['maybe']);
    // Nothing on the "never" list passes as a build tool either.
    expect(named(check({ 'dev-gpl2': { license: 'GPL-2.0-only', dev: true } }))).toEqual(['dev-gpl2']);
  });

  test('s001_r17_reads_npm_lock_shapes', () => {
    const lock = lockWith(
      {
        // A workspace folder package.json names is the project's own code.
        'packages/app': { license: 'GPL-3.0-or-later' },
        'node_modules/app': { link: true, resolved: 'packages/app' },
        // An optional peer that is not installed has no version and no source.
        'node_modules/peer': { version: undefined, optional: true, peer: true, dev: true },
        // An alias: the folder name differs from the package name.
        'node_modules/alias': { name: 'real-name', license: 'SSPL-1.0' },
        // A file: or vendored dependency is third-party code: its link is
        // skipped and its target is checked.
        'node_modules/vend': { link: true, resolved: 'vendor/vend' },
        'vendor/vend': { name: 'vend', license: 'SSPL-1.0' },
        'node_modules/ext': { link: true, resolved: '../ext' },
        '../ext': { license: 'GPL-2.0-only' },
        // A bundled dependency ships inside its parent, even with no version.
        'node_modules/parent': { license: 'MIT' },
        'node_modules/parent/node_modules/inside': { version: undefined, inBundle: true, license: 'SSPL-1.0' },
        // A git dependency with no version is still installed.
        'node_modules/from-git': {
          version: undefined,
          resolved: 'git+ssh://example.com/x.git#abc',
          license: 'EPL-2.0',
        },
      },
      { workspaces: ['packages/*'] },
    );
    const problems = checkNpmLock(lock, BASE);
    expect(named(problems).sort()).toEqual(['ext', 'from-git', 'inside', 'real-name', 'vend']);
    // Without the workspaces field, the folder is not known to be the project's.
    const noWorkspaces = checkNpmLock(lockWith({ 'packages/app': { license: 'GPL-3.0-or-later' } }), BASE);
    expect(named(noWorkspaces)).toEqual(['app']);
    // Wide patterns never make installed or outside packages workspaces.
    const third = {
      'node_modules/evil': { license: 'SSPL-1.0' },
      'packages/a/node_modules/evil2': { license: 'GPL-2.0-only' },
      '../ext': { license: 'GPL-2.0-only' },
      vend: { license: 'EPL-2.0' },
    };
    for (const workspaces of [['**'], { packages: ['**'] }, ['**/*'], ['packages/**'], ['*/*']]) {
      const wide = checkNpmLock(
        lockWith({ ...third, 'packages/a': { license: 'GPL-3.0-or-later' } }, { workspaces }),
        BASE,
      );
      expect(named(wide), JSON.stringify(workspaces)).toEqual(expect.arrayContaining(['evil', 'evil2', 'ext']));
      expect(named(wide), JSON.stringify(workspaces)).not.toContain('a');
    }
    // A pattern that itself goes up may name an outside folder.
    expect(
      named(checkNpmLock(lockWith({ '../ext': { license: 'GPL-2.0-only' } }, { workspaces: ['../*'] }), BASE)),
    ).toEqual([]);
  });

  test('s001_r17_bundled_packages_are_production_dependencies', () => {
    const lock = lockWith({
      svelte: { license: 'MIT' },
      '@tauri-apps/api': { license: 'Apache-2.0 OR MIT' },
      vitest: { license: 'MIT', dev: true },
      // Two copies of one name: the top one is dev-only, the nested one is not.
      x: { license: 'CC-BY-4.0', dev: true },
      y: { license: 'MIT' },
      'node_modules/y/node_modules/x': { license: 'MIT' },
      'node_modules/alias': { name: 'real-name', license: 'MIT' },
    });
    const sources = [
      'src/App.svelte',
      'node_modules/svelte/src/internal/client/index.js',
      'node_modules/@tauri-apps/api/core.js',
      'node_modules/vitest/dist/index.js',
      'node_modules/x/index.js',
      'node_modules/y/node_modules/x/index.js',
      'node_modules/alias/index.js',
      'node_modules/left/node_modules/@scope/inner/x.js',
    ];
    expect(packageKeysFromSources(sources)).toEqual([
      'node_modules/@tauri-apps/api',
      'node_modules/alias',
      'node_modules/left/node_modules/@scope/inner',
      'node_modules/svelte',
      'node_modules/vitest',
      'node_modules/x',
      'node_modules/y/node_modules/x',
    ]);
    const problems = bundledPackageProblems(packageKeysFromSources(sources), lock);
    expect(named(problems)).toEqual(['@scope/inner', 'vitest', 'x']);
    expect(problems.find((problem) => problem.package === 'vitest').message).toMatch(/dev/);
    expect(
      bundledPackageProblems(
        ['node_modules/svelte', 'node_modules/@tauri-apps/api', 'node_modules/y/node_modules/x', 'node_modules/alias'],
        lock,
      ),
    ).toEqual([]);
    // "node_modules" is a whole folder name in any case, and the folders
    // before it are part of the key.
    expect(
      packageKeysFromSources([
        'packages/a/node_modules/foo/x.js',
        'src/my_node_modules/x.js',
        'Node_Modules/vitest/x.js',
        'node_modules/@scope',
        'node_modules/',
      ]),
    ).toEqual(['node_modules/vitest', 'packages/a/node_modules/foo']);
    const workspaceCopy = lockWith({
      foo: { license: 'MIT' },
      'packages/a/node_modules/foo': { license: 'CC-BY-4.0', dev: true },
    });
    expect(named(bundledPackageProblems(['packages/a/node_modules/foo'], workspaceCopy))).toEqual(['foo']);
    // A dev-only file: dependency, as npm writes it: the dev flag is on the
    // link target, and a source may name either path.
    const fileDependency = lockWith({
      'node_modules/vend': { link: true, resolved: 'vendor/vend', version: undefined },
      'vendor/vend': { name: 'vend', license: 'CC-BY-4.0', dev: true },
    });
    for (const source of ['vendor/vend/index.js', 'node_modules/vend/index.js']) {
      const keys = packageKeysFromSources(['src/App.svelte', source], fileDependency);
      expect(named(bundledPackageProblems(keys, fileDependency)), source).toEqual(['vend']);
    }

    // Source maps: sourceRoot is applied, paths are read from the map's
    // folder, and a source that cannot be placed in the project is a problem.
    const project = mkdtempSync(join(tmpdir(), 'mediapp-bundle-'));
    try {
      mkdirSync(join(project, 'dist', 'assets'), { recursive: true });
      writeFileSync(
        join(project, 'dist', 'assets', 'a.js.map'),
        JSON.stringify({
          sourceRoot: '../../node_modules/',
          sources: ['vitest/dist/index.js', '\0vite/preload-helper'],
        }),
      );
      writeFileSync(
        join(project, 'dist', 'assets', 'b.js.map'),
        JSON.stringify({ sources: ['../../src/App.svelte', 'webpack://pkg/x.js', '../../../outside.js'] }),
      );
      const found = sourceMapSources(join(project, 'dist'), project);
      expect(found.sources.sort()).toEqual(['node_modules/vitest/dist/index.js', 'src/App.svelte']);
      const messages = found.problems.map((problem) => problem.message).join('\n');
      expect(messages).toContain('webpack://pkg/x.js');
      expect(messages).toContain('outside.js');
    } finally {
      rmSync(project, { recursive: true, force: true });
    }
  });

  test('s001_r17_real_lock_passes', () => {
    const command = spawnSync(process.execPath, [join(root, 'scripts', 'check-licenses.mjs')], {
      cwd: root,
      encoding: 'utf8',
    });
    expect(command.status, command.stdout).toBe(0);
    expect(command.stdout).toMatch(/Licence check passed: \d+ npm packages\./);
  });

  test('s001_r17_command_fails_and_names_the_package', () => {
    const folder = mkdtempSync(join(tmpdir(), 'mediapp-licences-'));
    try {
      const lock = join(folder, 'package-lock.json');
      writeFileSync(lock, JSON.stringify(lockWith({ gpl2: { license: 'GPL-2.0-only' } })));
      const script = join(root, 'scripts', 'check-licenses.mjs');
      const command = spawnSync(process.execPath, [script, '--lock', lock], { cwd: root, encoding: 'utf8' });
      expect(command.status).toBe(1);
      expect(command.stdout).toMatch(
        /^::error file=package-lock.json,title=Licence check S001-R17::gpl2@1\.0\.0 .*GPL-2\.0-only/m,
      );
      expect(command.stdout).toContain('Licence check failed: 1 problem(s).');
      // An unknown option is a usage error.
      expect(spawnSync(process.execPath, [script, '--nope'], { cwd: root, encoding: 'utf8' }).status).toBe(2);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
