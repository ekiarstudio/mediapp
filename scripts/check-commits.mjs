// Commit check (S001-R18): fails when a commit message carries an AI
// co-author trailer, a session trailer or a "Generated with" line, and names
// each such commit. The rules are in specs/001-app-skeleton/plan.md, "Commit
// check rules"; the names and addresses are in scripts/ai-attribution.json.
//
// Run: node scripts/check-commits.mjs [range]   (default HEAD^1..HEAD^2, the
// commits a pull request's merge commit brings in)

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { escapeData } from './annotations.mjs';
import { isMain } from './is-main.mjs';

const LISTS = JSON.parse(readFileSync(new URL('./ai-attribution.json', import.meta.url), 'utf8'));
const DOMAINS = LISTS.domains.map((domain) => domain.toLowerCase());
const BOTS = LISTS.botAddresses.map((pattern) => new RegExp(pattern, 'i'));
const PRODUCTS = LISTS.productNames.map((name) => name.toLowerCase().split(/[\s-]+/));
const MODEL_WORDS = new Set(LISTS.modelWords.map((word) => word.toLowerCase()));
const VERSION = /^v?\d+(?:\.\d+)*[a-z]{0,2}$/i;

const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const PRODUCT_IN_TEXT = new RegExp(
  `(?<![\\p{L}\\p{N}])(?:${LISTS.productNames.map(escapeRegExp).join('|')})(?![\\p{L}\\p{N}])`,
  'iu',
);

// Messages are read by plain code that looks at each character a bounded
// number of times, so no message can make the check slow.
const GENERATED = /^generated\s+(?:with|by)\b/i;
const isKeyCharacter = (c) => (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c === '-';

// Reads a trailer key the way git does: spaces or tabs, a key of letters,
// digits and hyphens, spaces or tabs, then ":". Returns the key in lower
// case and the value after the colon, or null when the line is no trailer.
export function trailerKey(line) {
  let index = 0;
  while (line[index] === ' ' || line[index] === '\t') index += 1;
  const start = index;
  while (index < line.length && isKeyCharacter(line[index].toLowerCase())) index += 1;
  if (index === start) return null;
  const key = line.slice(start, index).toLowerCase();
  while (line[index] === ' ' || line[index] === '\t') index += 1;
  if (line[index] !== ':') return null;
  return { key, value: line.slice(index + 1) };
}

const isCoauthor = (trailer) => trailer?.key === 'co-authored-by';
const isSession = (trailer) =>
  Boolean(trailer && trailer.key.length > '-session'.length && trailer.key.endsWith('-session'));
// Characters that end an address on either side of its "@".
const STOP = new Set([' ', '\t', '<', '>', '"', "'", '(', ')', ',', ';', '@']);
// Characters around a name that are not part of it.
const NAME_PUNCTUATION = /[<>[\]()"',;:]/g;

// True when a co-author name is a product name, alone or followed only by
// model words and versions ("Claude", "Claude Opus 5.5", "GPT-5").
export function isProductName(name) {
  const words = name
    .trim()
    .toLowerCase()
    .split(/[\s-]+/)
    .filter(Boolean);
  if (words.length > 20) return false;
  return PRODUCTS.some(
    (product) =>
      words.length >= product.length &&
      product.every((word, index) => words[index] === word) &&
      words.slice(product.length).every((word) => MODEL_WORDS.has(word) || VERSION.test(word)),
  );
}

// Every address-like token in a text, with its position: the characters on
// both sides of each "@" up to a space, bracket, quote or another "@".
// Linear in the length of the text.
export function addressesIn(text) {
  const addresses = [];
  let scannedTo = 0;
  for (let at = text.indexOf('@'); at !== -1; at = text.indexOf('@', at + 1)) {
    let start = at;
    while (start > scannedTo && !STOP.has(text[start - 1])) start -= 1;
    let end = at + 1;
    while (end < text.length && !STOP.has(text[end])) end += 1;
    scannedTo = at + 1;
    if (start < at && end > at + 1) addresses.push({ text: text.slice(start, end), start, end });
  }
  return addresses;
}

// Normalises an address token: no "mailto:", no brackets or punctuation
// around it, and a "]" kept only when it closes a "[" inside, as in
// "claude[bot]@...".
const isAlphanumeric = (c) => (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9');

// Loops rather than end-anchored patterns, which would backtrack.
export function cleanAddress(token) {
  let email = token.trim().toLowerCase();
  if (email.startsWith('mailto:')) email = email.slice('mailto:'.length);
  let start = 0;
  while (start < email.length && !isAlphanumeric(email[start])) start += 1;
  let end = email.length;
  let opens = 0;
  let closes = 0;
  for (let index = start; index < end; index += 1) {
    if (email[index] === '[') opens += 1;
    else if (email[index] === ']') closes += 1;
  }
  for (;;) {
    while (end > start && !isAlphanumeric(email[end - 1]) && email[end - 1] !== ']') {
      if (email[end - 1] === '[') opens -= 1;
      end -= 1;
    }
    if (end > start && email[end - 1] === ']' && closes > opens) {
      closes -= 1;
      end -= 1;
    } else {
      break;
    }
  }
  return email.slice(start, end);
}

function isAiAddress(token) {
  const email = cleanAddress(token);
  if (BOTS.some((bot) => bot.test(email))) return true;
  let domain = email.slice(email.lastIndexOf('@') + 1).match(/^[a-z0-9.-]+/)?.[0] ?? '';
  let end = domain.length;
  while (end > 0 && domain[end - 1] === '.') end -= 1;
  domain = domain.slice(0, end);
  return DOMAINS.some((listed) => domain === listed || domain.endsWith(`.${listed}`));
}

function coauthorIsAi(trailer) {
  const value = trailer.value;
  const addresses = addressesIn(value);
  if (addresses.some((address) => isAiAddress(address.text))) return true;
  // The name is what is left once the addresses and the punctuation around
  // them are removed.
  let name = '';
  let from = 0;
  for (const address of addresses) {
    name += ` ${value.slice(from, address.start)}`;
    from = address.end;
  }
  name += ` ${value.slice(from)}`;
  return isProductName(name.replace(NAME_PUNCTUATION, ' '));
}

// The trailer block, as git finds it: the last paragraph, ignoring trailing
// comment lines ("#") and blank lines, and never the first paragraph, which
// holds the subject. Returns [start, end) in physical lines, or null.
function trailerBlock(lines) {
  let end = lines.length;
  while (end > 0 && (lines[end - 1].trim() === '' || lines[end - 1].startsWith('#'))) end -= 1;
  if (end === 0) return null;
  let start = end;
  while (start > 0 && lines[start - 1].trim() !== '') start -= 1;
  if (start === 0) return null;
  return [start, end];
}

// Joins the folded lines of a trailer block: a line that starts with a space
// or tab continues the trailer above it, as git reads trailers. Returns
// { text, from, to }: the joined text and its physical lines [from, to).
function unfold(lines, offset) {
  const logical = [];
  let parts = null;
  let from = 0;
  let isTrailer = false;
  const flush = (to) => {
    if (parts) logical.push({ text: parts.join(' '), from, to });
  };
  lines.forEach((line, index) => {
    if (parts && isTrailer && (line[0] === ' ' || line[0] === '\t') && line.trim() !== '') {
      parts.push(line.trim());
      return;
    }
    flush(offset + index);
    parts = [line];
    from = offset + index;
    isTrailer = trailerKey(line) !== null;
  });
  flush(offset + lines.length);
  return logical;
}

// Checks one commit message. Returns [{ rule, line }] in the order found.
export function checkMessage(message) {
  const lines = message.split(/\r\n|\r|\n/);
  const block = trailerBlock(lines);
  const problems = [];
  const add = (rule, line) => problems.push({ rule, line: line.trim().slice(0, 500) });
  const flagged = new Set();

  // Every physical line, wherever it is: a co-author trailer and a
  // "Generated with" line are wrong anywhere in a message.
  lines.forEach((line, index) => {
    const trailer = trailerKey(line);
    const startsBlockTrailer = block && index >= block[0] && index < block[1] && line[0] !== ' ' && line[0] !== '\t';
    // Inside the trailer block, a line that starts a trailer is checked once
    // it is unfolded, below.
    if (isCoauthor(trailer) && !startsBlockTrailer && coauthorIsAi(trailer)) {
      add('ai-coauthor', line);
      flagged.add(index);
      return;
    }
    const text = line.replace(/^[^\p{L}\p{N}]+/u, '');
    if (GENERATED.test(text) && PRODUCT_IN_TEXT.test(text)) add('generated-line', line);
  });

  // The trailer block, unfolded: co-author and session trailers. A logical
  // line whose physical lines were already reported is not reported again.
  if (block) {
    for (const { text, from, to } of unfold(lines.slice(block[0], block[1]), block[0])) {
      let seen = false;
      for (let index = from; index < to && !seen; index += 1) seen = flagged.has(index);
      const trailer = trailerKey(text);
      if (isCoauthor(trailer)) {
        if (!seen && coauthorIsAi(trailer)) add('ai-coauthor', text);
      } else if (isSession(trailer)) {
        add('session-trailer', text);
      }
    }
  }
  return problems;
}

function git(args, cwd) {
  return spawnSync('git', args, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
}

// Reads the commits in a git range, oldest first, and checks each message.
// Records are split on NUL, which git never prints inside a message.
// Returns { error, commits, problems }; error is a message or null.
export function checkRange(range, { cwd = process.cwd() } = {}) {
  const fail = (error) => ({ error, commits: [], problems: [] });
  // A shallow clone stops the range at its boundary and checks too little.
  const shallow = git(['rev-parse', '--is-shallow-repository'], cwd);
  if (shallow.status === 0 && shallow.stdout.trim() === 'true') {
    return fail(
      'The repository is a shallow clone, so the range may be cut short. Fetch the full history (fetch-depth: 0).',
    );
  }
  const result = git(['log', '-z', '--reverse', '--format=%H%n%h%n%B', range, '--'], cwd);
  if (result.error || result.status !== 0) {
    const detail = (result.stderr || result.error?.message || '').trim();
    return fail(`git log ${range} failed: ${detail}`);
  }
  const commits = result.stdout
    .split('\0')
    .filter((record) => record.trim() !== '')
    .map((record) => {
      const [hash, short, ...rest] = record.replace(/^\n+/, '').split('\n');
      const message = rest.join('\n');
      return { hash, short, message, subject: message.split('\n')[0].trim() };
    });
  if (commits.length === 0) return fail(`The range ${range} has no commits to check.`);
  const problems = commits.flatMap((commit) =>
    checkMessage(commit.message).map((problem) => ({
      ...problem,
      short: commit.short,
      hash: commit.hash,
      subject: commit.subject,
    })),
  );
  return { error: null, commits, problems };
}

// The default range reads a pull request's merge commit; one with more than
// two parents would leave commits unchecked.
export function defaultRange({ cwd = process.cwd() } = {}) {
  const parents = git(['rev-list', '--parents', '-n', '1', 'HEAD'], cwd);
  if (parents.status === 0 && parents.stdout.trim().split(/\s+/).length > 3) {
    return { error: 'HEAD has more than two parents; give the range to check.' };
  }
  return { range: 'HEAD^1..HEAD^2' };
}

const REASONS = {
  'ai-coauthor': 'AI co-author trailer',
  'session-trailer': 'session trailer',
  'generated-line': '"Generated with" line',
};

if (isMain(import.meta)) {
  const chosen = process.argv[2] ? { range: process.argv[2] } : defaultRange();
  const { error, commits, problems } = chosen.error ? { error: chosen.error } : checkRange(chosen.range);
  if (error) {
    console.log(`::error title=Commit check S001-R18::${escapeData(error)}`);
    process.exitCode = 1;
  } else {
    for (const problem of problems) {
      const text = `${problem.short} "${problem.subject}": ${REASONS[problem.rule]}: ${problem.line}`;
      console.log(`::error title=Commit check S001-R18::${escapeData(text)}`);
    }
    if (problems.length) {
      console.log(`Commit check failed: ${problems.length} problem(s) in ${commits.length} commit(s).`);
      process.exitCode = 1;
    } else {
      console.log(`Commit check passed: ${commits.length} commit(s).`);
    }
  }
}
