// npm licence gate (S001-R17). Reads package-lock.json, and the bundled
// binaries of third_party/binaries.toml (S005-R10), and fails, naming the
// package, when a licence is missing, unreadable or not on the allowed list in
// licenses/allowed.json. Packages the lock file marks dev-only are build
// tools and may also use the build-only list. The rules are in
// specs/001-app-skeleton/plan.md, "Licence lists".
//
// Run: node scripts/check-licenses.mjs [--lock file] [--config file]
//        [--decisions file] [--bundle [dir]]
// With --bundle, also checks that every package found in the source maps of
// the built interface (default: dist) is a production dependency.

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { escapeData } from './annotations.mjs';
import { isMain } from './is-main.mjs';

const ID = /^[A-Za-z0-9][A-Za-z0-9.+-]*$/;
// An exception or clarification names the decision that allowed it.
const DECISION = /\bD-\d{3}\b/;

// --- Licence expressions ------------------------------------------------------

// SPDX operators are case-sensitive: "and", "Or" are not operators, so text
// such as "MIT and ISC" fails to parse instead of being guessed at.
function tokenize(text) {
  const tokens = [];
  for (const part of text
    .replace(/([()])/g, ' $1 ')
    .trim()
    .split(/\s+/)) {
    if (part === '') continue;
    if (part === '(' || part === ')') tokens.push({ type: part });
    else if (part === 'AND' || part === 'OR' || part === 'WITH') tokens.push({ type: part });
    else tokens.push({ type: 'id', value: part });
  }
  return tokens;
}

// Parses an SPDX licence expression. Returns { tree } or { error }. WITH binds
// tightest, then AND, then OR.
export function parseLicence(text) {
  if (typeof text !== 'string' || text.trim() === '') return { error: 'empty' };
  const tokens = tokenize(text);
  let at = 0;
  const fail = (message) => {
    throw new Error(message);
  };
  const atom = () => {
    const token = tokens[at];
    if (!token) fail('ends too early');
    if (token.type === '(') {
      at += 1;
      const inner = or();
      if (tokens[at]?.type !== ')') fail('a bracket is not closed');
      at += 1;
      return inner;
    }
    if (token.type !== 'id' || !ID.test(token.value)) fail(`"${token.value ?? token.type}" is not an identifier`);
    at += 1;
    if (tokens[at]?.type === 'WITH') {
      const exception = tokens[at + 1];
      if (exception?.type !== 'id' || !ID.test(exception.value)) fail('WITH needs an exception name');
      at += 2;
      return { type: 'id', value: `${token.value} WITH ${exception.value}` };
    }
    return { type: 'id', value: token.value };
  };
  const and = () => {
    const parts = [atom()];
    while (tokens[at]?.type === 'AND') {
      at += 1;
      parts.push(atom());
    }
    return parts.length === 1 ? parts[0] : { type: 'and', parts };
  };
  const or = () => {
    const parts = [and()];
    while (tokens[at]?.type === 'OR') {
      at += 1;
      parts.push(and());
    }
    return parts.length === 1 ? parts[0] : { type: 'or', parts };
  };
  try {
    const tree = or();
    if (at !== tokens.length) fail(`unexpected "${tokens[at].value ?? tokens[at].type}"`);
    return { tree };
  } catch (error) {
    return { error: error.message };
  }
}

function passes(tree, allowed) {
  if (tree.type === 'id') return allowed.has(tree.value);
  if (tree.type === 'and') return tree.parts.every((part) => passes(part, allowed));
  return tree.parts.some((part) => passes(part, allowed));
}

function identifiers(tree) {
  return tree.type === 'id' ? [tree.value] : tree.parts.flatMap(identifiers);
}

const baseOf = (id) => id.split(' WITH ')[0];

// Deprecated SPDX identifiers and the identifier each one means. A deprecated
// identifier is read only through a clarification that maps it exactly.
const DEPRECATED = {
  'GPL-1.0': 'GPL-1.0-only',
  'GPL-1.0+': 'GPL-1.0-or-later',
  'GPL-2.0': 'GPL-2.0-only',
  'GPL-2.0+': 'GPL-2.0-or-later',
  'GPL-3.0': 'GPL-3.0-only',
  'GPL-3.0+': 'GPL-3.0-or-later',
  'LGPL-2.0': 'LGPL-2.0-only',
  'LGPL-2.0+': 'LGPL-2.0-or-later',
  'LGPL-2.1': 'LGPL-2.1-only',
  'LGPL-2.1+': 'LGPL-2.1-or-later',
  'LGPL-3.0': 'LGPL-3.0-only',
  'LGPL-3.0+': 'LGPL-3.0-or-later',
  'AGPL-1.0': 'AGPL-1.0-only',
  'AGPL-3.0': 'AGPL-3.0-only',
};

// Writes an expression with every identifier in its listed or current
// spelling: case is ignored and deprecated identifiers are replaced.
function canonical(tree, spellings) {
  if (tree.type === 'id') {
    const [base, exception] = tree.value.split(' WITH ');
    const lower = base.toLowerCase();
    const fixed = spellings.get(lower) ?? base;
    return exception ? `${fixed} WITH ${exception}` : fixed;
  }
  const joiner = tree.type === 'and' ? ' AND ' : ' OR ';
  return `(${tree.parts.map((part) => canonical(part, spellings)).join(joiner)})`;
}

// --- The lock file ------------------------------------------------------------

// Matches lock-file keys against package.json "workspaces" patterns, segment
// by segment, as npm does: "*" is one folder name, "**" any number of them,
// a wildcard never matches ".." and nothing inside node_modules is a
// workspace (npm ignores "**/node_modules/**" there).
function workspaceTest(lock) {
  const root = lock.packages[''] ?? {};
  const patterns = Array.isArray(root.workspaces) ? root.workspaces : (root.workspaces?.packages ?? []);
  const split = (path) => path.replace(/\\/g, '/').replace(/^\.\//, '').replace(/\/+$/, '').split('/');
  const compiled = patterns.map((pattern) =>
    split(pattern).map((segment) =>
      segment === '**'
        ? '**'
        : new RegExp(
            `^${segment
              .replace(/[.+^${}()|[\]\\]/g, '\\$&')
              .replace(/\*/g, '[^/]*')
              .replace(/\?/g, '[^/]')}$`,
          ),
    ),
  );
  const matches = (pattern, parts, p = 0, k = 0) => {
    if (p === pattern.length) return k === parts.length;
    if (pattern[p] === '**') {
      for (let next = k; next <= parts.length; next += 1) {
        if (matches(pattern, parts, p + 1, next)) return true;
        if (next < parts.length && parts[next] === '..') return false;
      }
      return false;
    }
    if (k === parts.length) return false;
    const literal = pattern[p].source === `^${parts[k].replace(/[.+^${}()|[\]\\]/g, '\\$&')}$`;
    if (parts[k] === '..' && !literal) return false;
    return pattern[p].test(parts[k]) && matches(pattern, parts, p + 1, k + 1);
  };
  return (key) => {
    const parts = split(key);
    if (parts.some((part) => part.toLowerCase() === 'node_modules')) return false;
    return compiled.some((pattern) => matches(pattern, parts));
  };
}

// The installed third-party packages in a lock file. Only the root and the
// workspace folders package.json names are the project's own code; any other
// entry outside node_modules (a file: or vendored dependency) is checked. An
// optional or peer entry with no version and no source was never installed.
export function lockPackages(lock) {
  const isWorkspace = workspaceTest(lock);
  const packages = [];
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (path === '' || isWorkspace(path) || entry.link) continue;
    const notInstalled = !entry.version && !entry.resolved && !entry.integrity && !entry.inBundle;
    if (notInstalled && (entry.optional || entry.peer)) continue;
    const at = path.lastIndexOf('node_modules/');
    packages.push({
      key: path,
      name: entry.name ?? (at === -1 ? path.slice(path.lastIndexOf('/') + 1) : path.slice(at + 'node_modules/'.length)),
      version: entry.version ?? '?',
      licence: typeof entry.license === 'string' ? entry.license : '',
      // Only "dev" means dev-only; "devOptional" can be installed for a shipped package.
      devOnly: entry.dev === true,
    });
  }
  return packages;
}

function lockProblem(lock) {
  if (!lock || typeof lock !== 'object') return 'package-lock.json is not a JSON object.';
  if (!(lock.lockfileVersion >= 2)) {
    return `package-lock.json has lockfileVersion ${JSON.stringify(lock.lockfileVersion)}; the check needs version 2 or later. Run npm install with npm 7 or later.`;
  }
  if (!lock.packages || typeof lock.packages !== 'object' || Array.isArray(lock.packages)) {
    return 'package-lock.json has no "packages" section, so no package can be checked.';
  }
  return null;
}

// Decisions that cannot by themselves allow an AGPL package: D-007 says AGPL
// needs the owners' decision per package, and D-028 is the general rule.
const GENERAL_DECISIONS = new Set(['D-007', 'D-028']);

// A licence family: the letters an identifier starts with ("GPL" for
// "GPL-3.0-only", "LGPL" for "LGPL-2.1-or-later").
const familyOf = (id) => (baseOf(id).match(/^[A-Za-z]+/)?.[0] ?? '').toUpperCase();

// Families written out in full in package.json files.
const FAMILY_NAMES = [
  [/affero\s+general\s+public/i, 'AGPL'],
  [/(?:lesser|library)\s+general\s+public/i, 'LGPL'],
  [/(?<!(?:lesser|library|affero)\s+)general\s+public\s+licen[cs]e/i, 'GPL'],
  [/mozilla\s+public/i, 'MPL'],
  [/eclipse\s+public/i, 'EPL'],
  [/server[\s-]+side\s+public/i, 'SSPL'],
  [/common\s+development\s+and\s+distribution/i, 'CDDL'],
];

// The families of the given list that a licence text names, by short name
// ("GPLv2", "gpl-2.0-only") or in full ("GNU General Public License").
function familiesNamed(text, families) {
  const named = new Set();
  const short = new RegExp(`(?<![a-z])(${families.join('|')})(?:v\\d)?(?![a-z])`, 'gi');
  for (const match of text.matchAll(short)) named.add(match[1].toUpperCase());
  for (const [pattern, family] of FAMILY_NAMES) if (families.includes(family) && pattern.test(text)) named.add(family);
  // Any mention of Affero means AGPL ("Affero GPL"); the GPL it also
  // contains is then not read as plain GPL.
  if (/affero/i.test(text) && families.includes('AGPL')) {
    named.add('AGPL');
    named.delete('GPL');
  }
  return named;
}

// Whether a clarification from the stated text to the given licence is
// refused. Allowed: an exact respelling ("mit" to "MIT", "GPL-3.0" to
// "GPL-3.0-only"); text naming licence families, into a licence whose every
// part is of a family it names ("GPLv3" to "GPL-3.0-only", never to "MIT");
// and text that names no listed licence ("SEE LICENSE IN LICENSE").
function refusesClarification(stated, parsedStated, parsedLicence, spellings, families) {
  if (!parsedStated.error) {
    const respelled = canonical(parsedStated.tree, spellings);
    if (respelled === canonical(parsedLicence.tree, spellings) && respelled !== canonical(parsedStated.tree, new Map()))
      return false;
    // Text that already names a listed licence by its identifier is read as
    // that licence; only the exact respelling above may clarify it.
    if (identifiers(parsedStated.tree).some((id) => spellings.has(baseOf(id).toLowerCase()))) return true;
  }
  const named = familiesNamed(stated, families);
  if (named.size === 0) return false;
  const ids = identifiers(parsedLicence.tree);
  if (!ids.every((id) => named.has(familyOf(id)))) return true;
  // A version in the text ("GPLv2", "MPL 2.0") must be the version of every
  // licence it is clarified into.
  const versions = [...stated.matchAll(/(?<![\d.])(\d+)(?:\.\d+)?/g)].map((match) => match[1]);
  return versions.length > 0 && !ids.every((id) => versions.includes(baseOf(id).match(/-(\d+)\./)?.[1]));
}

// Checks the entries of licenses/allowed.json that apply per package, for
// one kind of package ('npm' or 'binaries'). decisions, when given, maps each
// decided ID in docs/DECISIONS.md to its text.
function readEntries(config, problems, decisions, kind = 'npm') {
  const perPackageOnly = new Set(config.perPackageOnly);
  const never = new Set(config.never);
  const listed = [...config.shipped, ...config.buildOnlyExtra, ...config.perPackageOnly, ...config.never].map(baseOf);
  const spellings = new Map(listed.map((id) => [id.toLowerCase(), id]));
  for (const [old, current] of Object.entries(DEPRECATED)) spellings.set(old.toLowerCase(), current);
  // Licence families on the lists that need care: text naming one of them is
  // only clarified into a licence of the same family.
  const families = [...new Set([...config.perPackageOnly, ...config.never].map(familyOf).filter(Boolean))];

  const exceptions = [];
  for (const exception of config.exceptions?.[kind] ?? []) {
    const label = `The exception for ${exception.name}`;
    const cited = (exception.reason ?? '').match(new RegExp(DECISION.source, 'g')) ?? [];
    if (!exception.name || !exception.licence) {
      problems.push({ package: exception.name ?? '(exception)', message: `${label} needs a name and a licence.` });
    } else if (!perPackageOnly.has(baseOf(exception.licence)) || never.has(exception.licence)) {
      problems.push({
        package: exception.name,
        message: `${label} names ${exception.licence}, which may not be allowed per package. Only these may, with or without a WITH exception: ${[...perPackageOnly].join(', ')}.`,
      });
    } else if (cited.length === 0) {
      problems.push({
        package: exception.name,
        message: `${label} must give a reason naming its decision in docs/DECISIONS.md, such as D-028.`,
      });
    } else if (decisions && cited.some((id) => !decisions.has(id))) {
      problems.push({
        package: exception.name,
        message: `${label} cites ${cited.filter((id) => !decisions.has(id)).join(', ')}, which is not a decided entry in docs/DECISIONS.md.`,
      });
    } else if (
      /^AGPL/i.test(exception.licence) &&
      !cited.some(
        (id) => !GENERAL_DECISIONS.has(id) && (!decisions || decisions.get(id).includes(`\`${exception.name}\``)),
      )
    ) {
      problems.push({
        package: exception.name,
        message: `${label} allows AGPL, which needs its own owners' decision naming this package in backticks (\`${exception.name}\`) (D-007), not only ${cited.join(', ')}.`,
      });
    } else {
      exceptions.push({ ...exception, used: false });
    }
  }
  const clarifications = [];
  for (const clarification of config.clarifications?.[kind] ?? []) {
    const label = `The clarification for ${clarification.name}@${clarification.version}`;
    const stated = clarification.stated;
    const parsedStated = typeof stated === 'string' && stated.trim() ? parseLicence(stated) : { error: 'none' };
    const parsedLicence = parseLicence(clarification.licence);
    if (!clarification.name || !clarification.version || typeof stated !== 'string') {
      problems.push({
        package: clarification.name ?? '(clarification)',
        message: `${label} needs a name, an exact version and "stated", the licence text the lock file shows ("" for none).`,
      });
    } else if (parsedLicence.error) {
      problems.push({
        package: clarification.name,
        message: `${label} gives "${clarification.licence}", which is not a valid licence expression.`,
      });
    } else if (refusesClarification(stated, parsedStated, parsedLicence, spellings, families)) {
      // A clarification reads text the check cannot read; it never relabels
      // a licence the lists name. That takes an exception.
      problems.push({
        package: clarification.name,
        message: `${label} replaces "${stated}", which names a licence the lists already know. A clarification may only read missing or unreadable text, respell an identifier (case, deprecated forms) as the same licence, or read text naming a licence family as a licence of that family.`,
      });
    } else if (!(clarification.reason ?? '').trim()) {
      problems.push({ package: clarification.name, message: `${label} must give a reason.` });
    } else {
      clarifications.push({ ...clarification, used: false });
    }
  }
  return { exceptions, clarifications };
}

// How restrictive a licence is, so that among exceptions that would each
// do, the least restrictive one is kept (D-022 keeps GPL code out).
function restrictiveness(licence) {
  if (/^AGPL/i.test(licence)) return 4;
  if (/^GPL/i.test(licence)) return 3;
  if (/^LGPL/i.test(licence)) return 2;
  return 1;
}

// Checks every package in an npm lock file. Returns [{ package, message }].
// options.decisions: the decision IDs in docs/DECISIONS.md, to check that
// each exception cites one that exists.
export function checkNpmLock(lock, config, { decisions } = {}) {
  const unreadable = lockProblem(lock);
  if (unreadable) return [{ package: '(package-lock.json)', message: unreadable }];

  const problems = [];
  const shipped = new Set(config.shipped);
  const buildOnly = new Set([...config.shipped, ...config.buildOnlyExtra]);
  const { exceptions, clarifications } = readEntries(config, problems, decisions);

  for (const pkg of lockPackages(lock)) {
    const label = `${pkg.name}@${pkg.version}`;
    const clarification = clarifications.find(
      (candidate) =>
        candidate.name === pkg.name &&
        candidate.version === pkg.version &&
        candidate.stated.trim() === pkg.licence.trim(),
    );
    if (clarification) clarification.used = true;
    const text = clarification ? clarification.licence : pkg.licence;
    if (!text.trim()) {
      problems.push({ package: pkg.name, message: `${label} states no licence.` });
      continue;
    }
    const parsed = parseLicence(text);
    if (parsed.error) {
      problems.push({
        package: pkg.name,
        message: `${label} has "${text}", which is not a valid licence expression (${parsed.error}). Add a clarification for it if its licence is known.`,
      });
      continue;
    }
    const base = pkg.devOnly ? buildOnly : shipped;
    if (passes(parsed.tree, base)) continue;
    // Use the fewest of this package's exceptions that make it pass, so an
    // exception that is not needed is reported.
    let needed = exceptions.filter((exception) => exception.name === pkg.name);
    const allowedWith = (list) => new Set([...base, ...list.map((exception) => exception.licence)]);
    if (needed.length && passes(parsed.tree, allowedWith(needed))) {
      const mostRestrictiveFirst = [...needed].sort((a, b) => restrictiveness(b.licence) - restrictiveness(a.licence));
      for (const exception of mostRestrictiveFirst) {
        const without = needed.filter((other) => other !== exception);
        if (passes(parsed.tree, allowedWith(without))) needed = without;
      }
      needed.forEach((exception) => {
        exception.used = true;
      });
      continue;
    }
    const list = pkg.devOnly ? 'the shipped or build-only list' : 'the shipped list';
    problems.push({
      package: pkg.name,
      message: `${label} is licensed "${text}", which is not on ${list}${pkg.devOnly ? '' : ' (it is not a dev-only package)'}.`,
    });
  }

  for (const exception of exceptions) {
    if (exception.used) continue;
    problems.push({
      package: exception.name,
      message: `The exception allowing ${exception.licence} for ${exception.name} is not used or not needed; remove it.`,
    });
  }
  for (const clarification of clarifications) {
    if (clarification.used) continue;
    problems.push({
      package: clarification.name,
      message: `The clarification for ${clarification.name}@${clarification.version} is not used: no installed package has that name, version and stated text "${clarification.stated}". Check whether the package changed, then update or remove it.`,
    });
  }
  return problems;
}

// Checks the bundled binaries of third_party/binaries.toml (S005-R10): each
// licence is on the shipped list or allowed for that binary by name in
// exceptions.binaries, under the same rules as an npm exception (D-028).
// binaries: the parsed [[binary]] tables. Returns [{ package, message }].
export function checkBinaries(binaries, config, { decisions } = {}) {
  const problems = [];
  const shipped = new Set(config.shipped);
  const { exceptions } = readEntries(config, problems, decisions, 'binaries');
  for (const binary of binaries) {
    const label = `The binary ${binary.name}@${binary.version}`;
    const text = typeof binary.licence === 'string' ? binary.licence : '';
    const parsed = text.trim() ? parseLicence(text) : { error: 'none' };
    if (parsed.error) {
      problems.push({
        package: binary.name ?? '(binary)',
        message: `${label} has licence "${text}", which is not a valid licence expression.`,
      });
      continue;
    }
    if (passes(parsed.tree, shipped)) continue;
    const own = exceptions.filter((exception) => exception.name === binary.name);
    if (own.length && passes(parsed.tree, new Set([...shipped, ...own.map((exception) => exception.licence)]))) {
      own.forEach((exception) => {
        exception.used = true;
      });
      continue;
    }
    problems.push({
      package: binary.name,
      message: `${label} is licensed "${text}", which is not on the shipped list and has no exception in exceptions.binaries.`,
    });
  }
  for (const exception of exceptions) {
    if (exception.used) continue;
    problems.push({
      package: exception.name,
      message: `The exception allowing ${exception.licence} for the binary ${exception.name} is not used; remove it.`,
    });
  }
  return problems;
}

// --- The built interface --------------------------------------------------------

// Lock-file keys (such as "node_modules/a/node_modules/@s/b") of the packages
// in a list of module paths relative to the project root.
// "node_modules" is matched as a whole folder name, in any letter case (as
// Windows reads paths), and the folders before it are kept, so a copy
// installed under a workspace is told apart from the one at the root.
// With the lock file, a source with no node_modules folder that lies inside
// a file: or vendored dependency (a lock key outside node_modules that is not
// a workspace) is given that dependency's key.
export function packageKeysFromSources(sources, lock = null) {
  const keys = new Set();
  const isModules = (part) => part?.toLowerCase() === 'node_modules';
  const isWorkspace = lock ? workspaceTest(lock) : () => false;
  const vendored = lock
    ? Object.keys(lock.packages ?? {}).filter(
        (key) => key !== '' && !key.split('/').some(isModules) && !isWorkspace(key),
      )
    : [];
  for (const source of sources) {
    const path = String(source).replace(/\\/g, '/');
    const parts = path.split('/');
    let index = parts.findIndex(isModules);
    if (index === -1) {
      const inside = vendored.filter((key) => path.toLowerCase().startsWith(`${key.toLowerCase()}/`));
      if (inside.length) keys.add(inside.reduce((a, b) => (b.length > a.length ? b : a)));
      continue;
    }
    const key = parts.slice(0, index);
    let found = false;
    while (isModules(parts[index]) && parts[index + 1]) {
      const scoped = parts[index + 1].startsWith('@');
      if (scoped && !parts[index + 2]) break;
      const end = index + (scoped ? 3 : 2);
      key.push('node_modules', ...parts.slice(index + 1, end));
      index = end;
      found = true;
    }
    if (found) keys.add(key.join('/'));
  }
  return [...keys].sort();
}

// Every package inside the interface bundle must be a production dependency,
// so a misplaced package cannot pass under the looser build-only list. Each
// copy is looked up by its install path, so two copies of one name are told
// apart.
export function bundledPackageProblems(keys, lock) {
  const unreadable = lockProblem(lock);
  if (unreadable) return [{ package: '(package-lock.json)', message: unreadable }];
  const problems = [];
  for (const key of keys) {
    let entry = lock.packages[key];
    // A link (a file: dependency) carries no dev flag; its target does.
    if (entry?.link) entry = lock.packages[entry.resolved] ?? entry;
    const at = key.lastIndexOf('node_modules/');
    const name =
      entry?.name ?? (at === -1 ? key.slice(key.lastIndexOf('/') + 1) : key.slice(at + 'node_modules/'.length));
    if (!entry) {
      problems.push({ package: name, message: `${key} is inside the interface bundle but not in package-lock.json.` });
    } else if (entry.dev === true) {
      problems.push({
        package: name,
        message: `${name} (${key}) is inside the interface bundle but is a dev dependency; move it to "dependencies".`,
      });
    }
  }
  return problems;
}

// Reads the sources of every source map under a folder, as paths relative to
// the project root. A source that cannot be placed in the project is a
// problem, not skipped. Modules with no file (names starting with NUL) are
// generated by the bundler and skipped.
export function sourceMapSources(dir, root) {
  const sources = [];
  const problems = [];
  const visit = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) {
        visit(path);
        continue;
      }
      if (!entry.name.endsWith('.map')) continue;
      const map = JSON.parse(readFileSync(path, 'utf8'));
      const sourceRoot = map.sourceRoot ?? '';
      for (const source of map.sources ?? []) {
        if (typeof source !== 'string' || source.startsWith('\0')) continue;
        let full = `${sourceRoot}${sourceRoot && !sourceRoot.endsWith('/') ? '/' : ''}${source}`;
        if (/^file:\/\//i.test(full)) full = fileURLToPath(full);
        else if (/^[a-z][a-z0-9+.-]*:/i.test(full) && !/^[a-z]:[\\/]/i.test(full)) {
          problems.push({
            package: '(bundle)',
            message: `${path}: the source "${full}" cannot be placed in the project.`,
          });
          continue;
        }
        const inProject = relative(root, resolve(dirname(path), full));
        if (inProject === '..' || inProject.startsWith(`..${sep}`) || isAbsolute(inProject)) {
          problems.push({ package: '(bundle)', message: `${path}: the source "${full}" is outside the project.` });
          continue;
        }
        sources.push(inProject.split(sep).join('/'));
      }
    }
  };
  visit(dir);
  return { sources, problems };
}

// --- Command ----------------------------------------------------------------------

// The decided entries of docs/DECISIONS.md: each "### D-NNN" heading under
// "## Decided", mapped to its text. Entries under "Decided in principle" or
// "Open" are not decisions an exception can rest on.
export function readDecisions(markdown) {
  const decisions = new Map();
  let inDecided = false;
  let current = null;
  for (const line of markdown.split(/\r?\n/)) {
    const section = /^## (.*)$/.exec(line);
    if (section) {
      inDecided = section[1].trim() === 'Decided';
      current = null;
      continue;
    }
    const heading = /^### (D-\d{3})\b/.exec(line);
    if (heading) {
      current = inDecided ? heading[1] : null;
      if (current) decisions.set(current, line);
      continue;
    }
    if (current) decisions.set(current, `${decisions.get(current)}\n${line}`);
  }
  return decisions;
}

const USAGE =
  'Usage: node scripts/check-licenses.mjs [--lock file] [--config file] [--decisions file] [--bundle [dir]]';

// Reads the command's options. Paths default to the repository's own files;
// the project root is the lock file's folder.
function parseArguments(args) {
  const repository = resolve(import.meta.dirname, '..');
  const options = {
    lock: join(repository, 'package-lock.json'),
    config: join(repository, 'licenses', 'allowed.json'),
    decisions: join(repository, 'docs', 'DECISIONS.md'),
    bundle: null,
  };
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    const next = args[index + 1];
    if (['--lock', '--config', '--decisions'].includes(arg)) {
      if (!next || next.startsWith('-')) return null;
      options[arg.slice(2)] = resolve(next);
      index += 1;
    } else if (arg === '--bundle') {
      options.bundle = next && !next.startsWith('-') ? resolve(next) : '';
      if (options.bundle) index += 1;
    } else {
      return null;
    }
  }
  if (options.bundle === '') options.bundle = join(dirname(options.lock), 'dist');
  return options;
}

if (isMain(import.meta)) {
  const options = parseArguments(process.argv.slice(2));
  if (!options) {
    console.error(USAGE);
    process.exit(2);
  }
  const root = dirname(options.lock);
  const lock = JSON.parse(readFileSync(options.lock, 'utf8'));
  const config = JSON.parse(readFileSync(options.config, 'utf8'));
  const decisions = readDecisions(readFileSync(options.decisions, 'utf8'));
  const problems = checkNpmLock(lock, config, { decisions });
  // The bundled binaries of the project the lock file belongs to, when it
  // records any.
  const binariesPath = join(root, 'third_party', 'binaries.toml');
  const binaries = existsSync(binariesPath) ? (parse(readFileSync(binariesPath, 'utf8')).binary ?? []) : null;
  if (binaries) problems.push(...checkBinaries(binaries, config, { decisions }));
  if (options.bundle) {
    const dir = options.bundle;
    const found = existsSync(dir) ? sourceMapSources(dir, root) : { sources: [], problems: [] };
    problems.push(...found.problems);
    if (found.sources.length === 0) {
      problems.push({ package: '(bundle)', message: `No source maps found in ${dir}; build the interface first.` });
    } else {
      problems.push(...bundledPackageProblems(packageKeysFromSources(found.sources, lock), lock));
    }
  }
  for (const problem of problems) {
    console.log(`::error file=package-lock.json,title=Licence check S001-R17::${escapeData(problem.message)}`);
  }
  if (problems.length) {
    console.log(`Licence check failed: ${problems.length} problem(s).`);
    process.exitCode = 1;
  } else {
    console.log(
      `Licence check passed: ${lockPackages(lock).length} npm packages.${binaries ? ` Bundled binaries: ${binaries.length}.` : ''}`,
    );
  }
}
