// Spec-and-test check (S001-R11 to R14). This file reads the specs: each
// spec's status (R13) and the requirements it defines. The rules are in
// specs/001-app-skeleton/plan.md, "Spec-and-test check rules".
//
// Markdown is read the way CommonMark reads it where that changes a result:
// code blocks (fenced and indented) are examples and are skipped, and a list
// item's text follows Markdown's rules for wrapped lines and paragraphs. When
// the reader cannot be sure, it reports a problem instead of guessing.
//
// Every problem is { file, line, message }, with `file` relative to the root
// and written with forward slashes.

import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, posix, resolve } from 'node:path';
import { escapeData, escapeProperty } from './annotations.mjs';
import { isMain } from './is-main.mjs';

export const STATUSES = ['Draft', 'Approved', 'In progress', 'Implemented', 'Superseded'];

const STATUS_VALUE = new RegExp(`^(${STATUSES.join('|')})(?:\\s*\\(.*\\))?$`);
const SPEC_FOLDER = /^\d{3}-[^/\\]+$/;
const REQUIREMENT_LINE = /^( *)([-*+]|\d{1,9}[.)])( +)\*\*(S\d{3}-([RN])\d+)\*\*/;
const LIST_ITEM = /^( *)(?:[-*+]|\d{1,9}[.)])(?: |$)/;
const HEADING = /^ {0,3}#{1,6}(?: |$)/;
const THEMATIC_BREAK = /^ *([-*_])(?: *\1){2,} *$/;
const FENCE_OPEN = /^( *)(`{3,}|~{3,})(.*)$/;
const FENCE_CLOSE = /^ *(`{3,}|~{3,}) *$/;
const REMOVED = /\(removed\s+\d{4}-\d{2}-\d{2}\)/;

const indentOf = (line) => /^ */.exec(line)[0].length;
const isBlank = (line) => line.trim() === '';

// Turns leading tabs into spaces (tab stops every 4 columns), as Markdown does.
function expandIndent(line) {
  const lead = /^[ \t]*/.exec(line)[0];
  if (!lead.includes('\t')) return line;
  let column = 0;
  for (const char of lead) column = char === '\t' ? column + 4 - (column % 4) : column + 1;
  return ' '.repeat(column) + line.slice(lead.length);
}

function splitLines(source) {
  return source.replace(/^﻿/, '').replace(/\r\n?/g, '\n').split('\n').map(expandIndent);
}

// Marks the lines that belong to a code block: fenced blocks (fences included)
// and indented blocks outside lists. Reports a fence that is never closed.
function codeLines(lines, file, problems) {
  const code = new Array(lines.length).fill(false);
  let fence = null;
  let inList = false;
  let afterBlank = true;
  let indentedCode = false;
  lines.forEach((line, index) => {
    if (fence) {
      code[index] = true;
      const close = FENCE_CLOSE.exec(line);
      if (close && close[1][0] === fence.char && close[1].length >= fence.length) fence = null;
      return;
    }
    if (isBlank(line)) {
      afterBlank = true;
      return;
    }
    const indent = indentOf(line);
    if (indent >= 4 && !inList && (afterBlank || indentedCode)) {
      code[index] = true;
      indentedCode = true;
      afterBlank = false;
      return;
    }
    indentedCode = false;
    const open = FENCE_OPEN.exec(line);
    // A backtick fence cannot have a backtick in its info string.
    if (open && !(open[2][0] === '`' && open[3].includes('`'))) {
      code[index] = true;
      fence = { char: open[2][0], length: open[2].length, line: index + 1 };
      afterBlank = false;
      return;
    }
    if (LIST_ITEM.test(line) && indent <= 3) inList = true;
    else if (indent <= 3 && (HEADING.test(line) || THEMATIC_BREAK.test(line))) inList = false;
    else if (indent < 2 && afterBlank) inList = false;
    afterBlank = false;
  });
  if (fence) {
    problems.push({
      file,
      line: fence.line,
      message:
        'This code block is never closed, so everything after it would be ignored. Close it with a matching fence.',
    });
  }
  return code;
}

// Splits a table row into cells, keeping escaped pipes (\|) inside a cell.
function tableCells(line) {
  return line.split(/(?<!\\)\|/).map((cell) => cell.trim().replace(/\\\|/g, '|'));
}

function readStatus(lines, code, file, problems) {
  let found = null;
  lines.forEach((line, index) => {
    if (code[index] || indentOf(line) > 3 || !line.includes('|')) return;
    const cells = tableCells(line);
    const at = cells.indexOf('**Status**');
    if (at === -1) return;
    if (found) {
      problems.push({
        file,
        line: index + 1,
        message: `A second Status row; the status is already given on line ${found.line}. Keep one.`,
      });
      return;
    }
    const value = cells[at + 1] ?? '';
    const match = STATUS_VALUE.exec(value);
    found = { line: index + 1, status: match ? match[1] : null };
    if (!match) {
      problems.push({
        rule: 'R13',
        file,
        line: index + 1,
        message: `Unknown status ${JSON.stringify(value)}. The status must be one of ${STATUSES.join(', ')}, optionally followed by one note in brackets.`,
      });
    }
  });
  if (!found) {
    problems.push({
      rule: 'R13',
      file,
      line: 1,
      message: `No Status row. Add "| **Status** | Draft |" (or ${STATUSES.slice(1).join(', ')}) to the table at the top.`,
    });
    return null;
  }
  return found.status;
}

// Returns the text of the list item that starts at `start`: wrapped lines and
// indented paragraphs after a blank line, as Markdown reads them. Code blocks
// inside the item are examples and are left out. A nested requirement is an
// item of its own, so it ends this one.
function itemText(lines, code, start, contentIndent) {
  const text = [lines[start]];
  for (let index = start + 1; index < lines.length; index += 1) {
    const line = lines[index];
    const indent = indentOf(line);
    if (code[index]) {
      if (indent < contentIndent && FENCE_OPEN.test(line)) break;
      continue;
    }
    if (isBlank(line)) {
      let next = index + 1;
      while (next < lines.length && isBlank(lines[next])) next += 1;
      if (next >= lines.length || indentOf(lines[next]) < contentIndent) break;
      continue;
    }
    if (REQUIREMENT_LINE.test(line)) break;
    if (indent < contentIndent && (LIST_ITEM.test(line) || HEADING.test(line) || THEMATIC_BREAK.test(line))) {
      break;
    }
    text.push(line);
  }
  return text.map((line) => line.trim()).join(' ');
}

// Reads one spec file's text. Returns { file, status, requirements, problems }.
export function parseSpec(source, file) {
  const lines = splitLines(source);
  const problems = [];
  const code = codeLines(lines, file, problems);
  const status = readStatus(lines, code, file, problems);
  const requirements = [];
  lines.forEach((line, index) => {
    if (code[index]) return;
    const match = REQUIREMENT_LINE.exec(line);
    if (!match) return;
    const [, indent, marker, gap, id, kind] = match;
    const contentIndent = indent.length + marker.length + gap.length;
    const text = itemText(lines, code, index, contentIndent);
    requirements.push({ id, kind, file, line: index + 1, status, removed: REMOVED.test(text) });
  });
  return { file, status, requirements, problems };
}

// Reads every specs/NNN-*/spec.md under `root`. The name must be exactly
// spec.md, so Windows and Linux read the same files.
// Returns { specs, requirements: Map(id -> requirement), problems }.
export function readSpecs(root) {
  const specsDir = join(root, 'specs');
  const problems = [];
  const specs = [];
  const requirements = new Map();
  if (!existsSync(specsDir)) {
    return { specs, requirements, problems: [{ file: 'specs', line: 1, message: 'No specs folder.' }] };
  }
  const folders = readdirSync(specsDir)
    .filter((name) => SPEC_FOLDER.test(name) && statSync(join(specsDir, name)).isDirectory())
    .sort();
  for (const folder of folders) {
    const names = readdirSync(join(specsDir, folder));
    for (const name of names) {
      if (name !== 'spec.md' && name.toLowerCase() === 'spec.md') {
        problems.push({
          file: `specs/${folder}/${name}`,
          line: 1,
          message: `Name this file "spec.md" in lower case; "${name}" is not read on every system.`,
        });
      }
    }
    if (!names.includes('spec.md')) continue;
    const file = `specs/${folder}/spec.md`;
    const spec = parseSpec(readFileSync(join(specsDir, folder, 'spec.md'), 'utf8'), file);
    specs.push(spec);
    problems.push(...spec.problems);
    for (const requirement of spec.requirements) {
      const first = requirements.get(requirement.id);
      if (first) {
        problems.push({
          file: requirement.file,
          line: requirement.line,
          message: `Duplicate requirement ID ${requirement.id}; it is already defined in ${first.file} line ${first.line}.`,
        });
        continue;
      }
      requirements.set(requirement.id, requirement);
    }
  }
  return { specs, requirements, problems };
}

// ---------------------------------------------------------------------------
// Finding tests (R11, R12)
//
// A test names a requirement when its name starts with the lower-case ID
// followed by "_", a space or the end of the name: s001_r1_... names S001-R1
// and never S001-R11. Each test is { name, id, file, line, kind, counted }.
//
// `counted` is true only for a test that is always declared and always runs
// (it may still skip itself at run time). Not counted:
// - JS/TS: .skip, .todo, .skipIf, .runIf, .fails, the x... aliases, the same
//   through an options object ({ skip: true }), tests inside such a describe,
//   and tests declared conditionally (inside if, for, &&, a ternary, or any
//   block that is not a describe callback);
// - Rust: #[ignore], cfg_attr(..., ignore), a cfg (other than cfg(test)) on
//   the test, its module or its module file, and tests not at module level
//   (inside a fn, impl or macro body), which the Rust test runner never runs.

const TEST_NAME = /^(s\d{3})_([rn]\d+)(?:[_ ]|$)/;
const TEST_NAME_PREFIX = /^(s\d{3})_([rn]\d+)[_ ]/;
const SKIPPED_DIRS = new Set(['node_modules', 'target', 'dist', '.git', 'fixtures']);

// `complete` is false when only the start of the name is known (a template
// with an expression): then the ID must be followed by "_" or a space.
export function idOfTestName(name, complete = true) {
  const match = (complete ? TEST_NAME : TEST_NAME_PREFIX).exec(name);
  return match ? `${match[1]}-${match[2]}`.toUpperCase() : null;
}

function lineStarts(source) {
  const starts = [0];
  for (let index = 0; index < source.length; index += 1) {
    if (source[index] === '\n') starts.push(index + 1);
  }
  return starts;
}

function lineAt(starts, offset) {
  let low = 0;
  let high = starts.length - 1;
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (starts[middle] <= offset) low = middle;
    else high = middle - 1;
  }
  return low + 1;
}

// --- TypeScript and JavaScript ----------------------------------------------

const REGEX_AFTER_WORDS = new Set([
  'return',
  'typeof',
  'instanceof',
  'in',
  'of',
  'new',
  'delete',
  'void',
  'throw',
  'case',
  'do',
  'else',
  'yield',
  'await',
]);
const SIMPLE_ESCAPES = { n: '\n', t: '\t', r: '\r', b: '\b', f: '\f', v: '\v', 0: '\0' };

function decodeEscapes(raw) {
  return raw.replace(
    /\\(?:x([0-9a-fA-F]{2})|u\{([0-9a-fA-F]+)\}|u([0-9a-fA-F]{4})|(\r?\n)|([\s\S]))/g,
    (whole, hex, braced, unicode, newline, other) => {
      if (hex) return String.fromCodePoint(parseInt(hex, 16));
      if (braced) return String.fromCodePoint(parseInt(braced, 16));
      if (unicode) return String.fromCharCode(parseInt(unicode, 16));
      if (newline) return '';
      return SIMPLE_ESCAPES[other] ?? other;
    },
  );
}

function skipQuoted(source, start) {
  const quote = source[start];
  let index = start + 1;
  while (index < source.length && source[index] !== quote && source[index] !== '\n') {
    index += source[index] === '\\' ? 2 : 1;
  }
  return index + 1;
}

// Reads a template literal starting at a backtick. Expressions inside ${...}
// are read with the full tokenizer, so regular expressions, strings and
// comments inside them cannot hide the rest of the file. Returns the end
// offset, the text before the first expression, and whether there was none.
function readTemplate(source, start) {
  let index = start + 1;
  let raw = '';
  let complete = true;
  while (index < source.length) {
    const char = source[index];
    if (char === '\\') {
      if (complete) raw += source.slice(index, index + 2);
      index += 2;
    } else if (char === '`') {
      return { end: index + 1, text: decodeEscapes(raw), complete };
    } else if (char === '$' && source[index + 1] === '{') {
      complete = false;
      index = tokenizeJs(source, index + 2, true).end;
    } else {
      if (complete) raw += char;
      index += 1;
    }
  }
  return { end: source.length, text: decodeEscapes(raw), complete };
}

function regexAllowed(tokens) {
  const last = tokens[tokens.length - 1];
  if (!last) return true;
  if (last.type === 'word') return REGEX_AFTER_WORDS.has(last.value);
  if (last.type !== 'punct') return false;
  if ([')', ']', '}'].includes(last.value)) return false;
  if (last.value === '++' || last.value === '--') {
    // After a postfix ++ or -- (i++ / 2), a slash divides.
    const before = tokens[tokens.length - 2];
    return !(before && (before.type !== 'punct' || [')', ']'].includes(before.value)));
  }
  return true;
}

// Splits JavaScript or TypeScript into tokens, dropping comments, so names in
// comments, strings, regular expressions and templates are never taken for
// tests. With `untilBrace`, stops after the brace that closes a ${ expression.
function tokenizeJs(source, start = 0, untilBrace = false) {
  const tokens = [];
  let index = start;
  let depth = 0;
  while (index < source.length) {
    const char = source[index];
    if (/\s/.test(char)) {
      index += 1;
    } else if (char === '/' && source[index + 1] === '/') {
      const end = source.indexOf('\n', index);
      index = end === -1 ? source.length : end;
    } else if (char === '/' && source[index + 1] === '*') {
      const end = source.indexOf('*/', index + 2);
      index = end === -1 ? source.length : end + 2;
    } else if (char === "'" || char === '"') {
      const end = skipQuoted(source, index);
      const raw = source.slice(index + 1, Math.max(index + 1, end - 1));
      tokens.push({ type: 'string', value: decodeEscapes(raw), complete: true, offset: index });
      index = end;
    } else if (char === '`') {
      const { end, text, complete } = readTemplate(source, index);
      tokens.push({ type: 'string', value: text, complete, offset: index });
      index = end;
    } else if (/[A-Za-z_$]/.test(char)) {
      const word = /^[A-Za-z_$][\w$]*/.exec(source.slice(index, index + 200))[0];
      tokens.push({ type: 'word', value: word, offset: index });
      index += word.length;
    } else if (/\d/.test(char)) {
      const number = /^[\w.]+/.exec(source.slice(index, index + 100))[0];
      tokens.push({ type: 'number', value: number, offset: index });
      index += number.length;
    } else if (char === '/' && regexAllowed(tokens)) {
      let end = -1;
      let inClass = false;
      for (let probe = index + 1; probe < source.length; probe += 1) {
        const c = source[probe];
        if (c === '\n') break;
        if (c === '\\') probe += 1;
        else if (c === '[') inClass = true;
        else if (c === ']') inClass = false;
        else if (c === '/' && !inClass) {
          end = probe + 1;
          break;
        }
      }
      if (end === -1) {
        tokens.push({ type: 'punct', value: '/', offset: index });
        index += 1;
      } else {
        while (end < source.length && /\w/.test(source[end])) end += 1;
        tokens.push({ type: 'regex', value: source.slice(index, end), offset: index });
        index = end;
      }
    } else {
      const pair = source.slice(index, index + 2);
      const value = ['++', '--', '=>', '&&', '||', '??', '?.'].includes(pair) ? pair : char;
      if (value === '{') depth += 1;
      if (value === '}') {
        if (untilBrace && depth === 0) return { tokens, end: index + 1 };
        depth -= 1;
      }
      tokens.push({ type: 'punct', value, offset: index });
      index += value.length;
    }
  }
  return { tokens, end: source.length };
}

const TEST_CALLEES = new Set(['test', 'it', 'xit', 'xtest']);
const GROUP_CALLEES = new Set(['describe', 'suite', 'xdescribe']);
const NOT_RUN = new Set(['skip', 'todo', 'skipIf', 'runIf', 'fails']);
const CALLED_MODIFIERS = new Set(['each', 'for', 'skipIf', 'runIf']);
const NOT_A_CALL_AFTER = new Set(['.', '#']);
const NOT_A_CALL_AFTER_WORDS = new Set(['new', 'function', 'class', 'typeof']);

// For every token: the index of the innermost bracket ( [ { around it, and
// for every opening bracket: the index of its closing one.
function bracketStructure(tokens) {
  const parent = new Array(tokens.length).fill(-1);
  const closeOf = new Map();
  const openOf = new Map();
  const stack = [];
  tokens.forEach((token, index) => {
    parent[index] = stack.length ? stack[stack.length - 1] : -1;
    if (token.type !== 'punct') return;
    if (['(', '[', '{'].includes(token.value)) stack.push(index);
    else if ([')', ']', '}'].includes(token.value) && stack.length) {
      const open = stack.pop();
      closeOf.set(open, index);
      openOf.set(index, open);
      parent[index] = stack.length ? stack[stack.length - 1] : -1;
    }
  });
  return { parent, closeOf, openOf };
}

// True when an options object ({ skip: true }) stops the test from running.
function optionsSkip(tokens, open, close) {
  let depth = 0;
  for (let index = open + 1; index < close; index += 1) {
    const token = tokens[index];
    if (token.type === 'punct' && ['(', '[', '{'].includes(token.value)) depth += 1;
    if (token.type === 'punct' && [')', ']', '}'].includes(token.value)) depth -= 1;
    if (depth !== 0 || token.type !== 'word' || !NOT_RUN.has(token.value)) continue;
    const next = tokens[index + 1];
    if (next?.type === 'punct' && (next.value === ',' || next.value === '}')) return true;
    if (next?.type === 'punct' && next.value === ':') {
      const value = tokens[index + 2];
      if (!(value?.type === 'word' && value.value === 'false')) return true;
    }
  }
  return false;
}

function findJsTests(source, file) {
  const { tokens } = tokenizeJs(source);
  const { parent, closeOf, openOf } = bracketStructure(tokens);
  const starts = lineStarts(source);
  const isPunct = (token, ...values) => token?.type === 'punct' && values.includes(token.value);
  const groups = new Map();
  const found = [];

  // A block is a describe callback when it is the body of a function passed
  // directly to a describe call that is itself always declared and running.
  const runningGroupOf = (brace) => {
    if (!isPunct(tokens[brace], '{')) return null;
    const before = tokens[brace - 1];
    let isFunctionBody = isPunct(before, '=>');
    if (!isFunctionBody && isPunct(before, ')')) {
      const open = openOf.get(brace - 1);
      const word = tokens[open - 1];
      isFunctionBody =
        (word?.type === 'word' && word.value === 'function') ||
        (word?.type === 'word' && tokens[open - 2]?.type === 'word' && tokens[open - 2].value === 'function');
    }
    return isFunctionBody ? (groups.get(parent[brace]) ?? null) : null;
  };

  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token.type !== 'word') continue;
    const isTest = TEST_CALLEES.has(token.value);
    const isGroup = GROUP_CALLEES.has(token.value);
    if (!isTest && !isGroup) continue;
    const previous = tokens[index - 1];
    if (isPunct(previous, ...NOT_A_CALL_AFTER)) continue;
    if (previous?.type === 'word' && NOT_A_CALL_AFTER_WORDS.has(previous.value)) continue;

    const modifiers = [];
    let at = index + 1;
    while (isPunct(tokens[at], '.') && tokens[at + 1]?.type === 'word') {
      modifiers.push(tokens[at + 1].value);
      at += 2;
      if (CALLED_MODIFIERS.has(modifiers[modifiers.length - 1]) && isPunct(tokens[at], '(')) {
        at = (closeOf.get(at) ?? tokens.length - 1) + 1;
      }
    }
    if (!isPunct(tokens[at], '(')) continue;
    const close = closeOf.get(at) ?? tokens.length - 1;

    // Always declared: a statement of its own, at top level or directly in a
    // running describe callback.
    const statementStart = !previous || isPunct(previous, ';', '{', '}');
    const container = parent[index];
    const enclosingGroup = container === -1 ? null : runningGroupOf(container);
    const declared = statementStart && (container === -1 || enclosingGroup !== null);

    const title = tokens[at + 1];
    const afterTitle = tokens[at + 2];
    const validTitle = title?.type === 'string' && isPunct(afterTitle, ',', ')');
    let skipped = token.value.startsWith('x') || modifiers.some((name) => NOT_RUN.has(name));
    if (validTitle && isPunct(afterTitle, ',') && isPunct(tokens[at + 3], '{')) {
      const optionsClose = closeOf.get(at + 3);
      if (optionsClose !== undefined && optionsSkip(tokens, at + 3, optionsClose)) skipped = true;
    }
    const running = declared && !skipped && (container === -1 || enclosingGroup.running);

    if (isGroup) {
      groups.set(at, { running });
      continue;
    }
    if (!validTitle) continue;
    found.push({
      name: title.value,
      id: idOfTestName(title.value, title.complete),
      file,
      line: lineAt(starts, title.offset),
      kind: 'js',
      counted: running,
    });
    index = at;
  }
  return found;
}

// --- Rust --------------------------------------------------------------------

// Replaces comments and the contents of strings and char literals with
// spaces, keeping every offset and line break, so names inside them are
// never read as code.
function blankRust(source) {
  const out = source.split('');
  const blank = (from, to) => {
    for (let index = from; index < to; index += 1) if (out[index] !== '\n') out[index] = ' ';
  };
  let index = 0;
  while (index < source.length) {
    const char = source[index];
    const rest = source.slice(index, index + 300);
    if (char === '/' && source[index + 1] === '/') {
      const end = source.indexOf('\n', index);
      const stop = end === -1 ? source.length : end;
      blank(index, stop);
      index = stop;
      continue;
    }
    if (char === '/' && source[index + 1] === '*') {
      let depth = 1;
      let probe = index + 2;
      while (probe < source.length && depth > 0) {
        if (source[probe] === '/' && source[probe + 1] === '*') {
          depth += 1;
          probe += 2;
        } else if (source[probe] === '*' && source[probe + 1] === '/') {
          depth -= 1;
          probe += 2;
        } else probe += 1;
      }
      blank(index, probe);
      index = probe;
      continue;
    }
    const raw = /^[bc]?r(#*)"/.exec(rest);
    if (raw && !/\w/.test(source[index - 1] ?? '')) {
      const closing = `"${raw[1]}`;
      const end = source.indexOf(closing, index + raw[0].length);
      const stop = end === -1 ? source.length : end + closing.length;
      blank(index + raw[0].length, stop - closing.length);
      index = stop;
      continue;
    }
    if (char === '"') {
      let probe = index + 1;
      while (probe < source.length && source[probe] !== '"') probe += source[probe] === '\\' ? 2 : 1;
      blank(index + 1, probe);
      index = probe + 1;
      continue;
    }
    if (char === "'") {
      const literal = /^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'/u.exec(rest);
      if (literal) {
        blank(index + 1, index + literal[0].length - 1);
        index += literal[0].length;
        continue;
      }
    }
    index += 1;
  }
  return out.join('');
}

const RUST_TEST_ATTRIBUTE = /^#\[\s*(?:[A-Za-z_]\w*\s*::\s*)*test\s*(?:\(|\])/;
const RUST_VISIBILITY = '(?:pub(?:\\s*\\([^)]*\\))?\\s+)?';
const RUST_FN = new RegExp(
  `^${RUST_VISIBILITY}(?:(?:async|unsafe|const|extern(?:\\s+"[^"]*")?)\\s+)*fn\\s+(?:r#)?([A-Za-z_]\\w*)`,
);
const RUST_MOD = new RegExp(`^${RUST_VISIBILITY}(?:unsafe\\s+)?mod\\s+(?:r#)?([A-Za-z_]\\w*)\\s*([{;])`);

// Splits "a, b(c, d), e" on its top-level commas.
function topLevelParts(text) {
  const parts = [];
  let depth = 0;
  let current = '';
  for (const char of text) {
    if (char === '(') depth += 1;
    if (char === ')') depth -= 1;
    if (char === ',' && depth === 0) {
      parts.push(current.trim());
      current = '';
    } else current += char;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

// True when an attribute means the item is not always compiled and run
// during a test run.
function isConditional(attribute) {
  const body = attribute
    .replace(/^#!?\[\s*/, '')
    .replace(/\]\s*$/, '')
    .trim();
  const cfg = /^cfg\s*\(([\s\S]*)\)$/.exec(body);
  if (cfg) {
    const condition = cfg[1].trim();
    if (condition === 'test') return false;
    const any = /^any\s*\(([\s\S]*)\)$/.exec(condition);
    return !(any && topLevelParts(any[1]).includes('test'));
  }
  if (/^ignore\b/.test(body)) return true;
  if (/^cfg_attr\s*\(/.test(body)) return /\bignore\b/.test(body);
  return false;
}

function readAttribute(text, start) {
  let depth = 0;
  for (let index = start; index < text.length; index += 1) {
    if (text[index] === '[') depth += 1;
    if (text[index] === ']') {
      depth -= 1;
      if (depth === 0) return index + 1;
    }
  }
  return text.length;
}

// Returns { tests, conditionalModules }. conditionalModules lists the
// out-of-line modules (mod name;) compiled only under a cfg, with any
// #[path = "..."] they carry.
function findRustTests(source, file) {
  const text = blankRust(source);
  const starts = lineStarts(source);
  const tests = [];
  const conditionalModules = [];
  const blocks = [];
  let fileConditional = false;
  let pendingModule = null;
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    if (char === '{') {
      const isModule = pendingModule?.brace === index;
      blocks.push({ isModule, conditional: isModule && pendingModule.conditional });
      if (isModule) pendingModule = null;
      index += 1;
      continue;
    }
    if (char === '}') {
      blocks.pop();
      index += 1;
      continue;
    }
    if (text.startsWith('#![', index)) {
      const end = readAttribute(text, index + 2);
      if (isConditional(text.slice(index, end))) {
        if (blocks.length === 0) fileConditional = true;
        else blocks[blocks.length - 1].conditional = true;
      }
      index = end;
      continue;
    }
    const startsItem = text.startsWith('#[', index) || (/[A-Za-z_]/.test(char) && !/\w/.test(text[index - 1] ?? ''));
    if (!startsItem) {
      index += 1;
      continue;
    }
    const attributes = [];
    let at = index;
    for (;;) {
      let probe = at;
      while (/\s/.test(text[probe] ?? '')) probe += 1;
      if (!text.startsWith('#[', probe)) break;
      const end = readAttribute(text, probe + 1);
      attributes.push({ text: text.slice(probe, end), source: source.slice(probe, end) });
      at = end;
    }
    while (attributes.length && /\s/.test(text[at] ?? '')) at += 1;
    const rest = text.slice(at, at + 400);
    const conditional = attributes.some((attribute) => isConditional(attribute.text));
    const fn = RUST_FN.exec(rest);
    const module = RUST_MOD.exec(rest);
    if (fn && attributes.some((attribute) => RUST_TEST_ATTRIBUTE.test(attribute.text))) {
      const atModuleLevel = blocks.every((block) => block.isModule);
      const inConditional = fileConditional || blocks.some((block) => block.conditional);
      tests.push({
        name: fn[1],
        id: idOfTestName(fn[1]),
        file,
        line: lineAt(starts, at + fn[0].length - fn[1].length),
        kind: 'rust',
        counted: !conditional && atModuleLevel && !inConditional,
      });
    } else if (module) {
      if (module[2] === '{') {
        const brace = at + module[0].length - 1;
        if (pendingModule?.brace !== brace) pendingModule = { brace, conditional };
      } else if (conditional || blocks.some((block) => block.conditional) || fileConditional) {
        const path = attributes
          .map((attribute) => /^#\[\s*path\s*=\s*"([^"]*)"\s*\]$/.exec(attribute.source)?.[1])
          .find(Boolean);
        conditionalModules.push({ name: module[1], path: path ?? null });
      }
    }
    if (attributes.length) index = at;
    else index += /^[A-Za-z_]\w*/.exec(text.slice(index, index + 200))?.[0].length ?? 1;
  }
  return { tests, conditionalModules };
}

// The files (and folders of submodules) that a conditional `mod name;` in
// `file` brings in, so their tests are not counted either.
function conditionalModuleTargets(file, module) {
  const dir = posix.dirname(file);
  const base = posix.basename(file);
  if (module.path) {
    const target = posix.normalize(posix.join(dir, module.path));
    return { files: [target], prefixes: [`${target.replace(/\.rs$/, '')}/`] };
  }
  const moduleDir = ['lib.rs', 'main.rs', 'mod.rs'].includes(base) ? dir : `${dir}/${base.replace(/\.rs$/, '')}`;
  return {
    files: [`${moduleDir}/${module.name}.rs`, `${moduleDir}/${module.name}/mod.rs`],
    prefixes: [`${moduleDir}/${module.name}/`],
  };
}

// --- Walking the tree --------------------------------------------------------

function walk(root, relative, visit) {
  const path = relative ? join(root, relative) : root;
  const entries = readdirSync(path, { withFileTypes: true }).sort((a, b) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
  );
  for (const entry of entries) {
    const child = relative ? `${relative}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      if (SKIPPED_DIRS.has(entry.name)) continue;
      walk(root, child, visit);
    } else if (entry.isFile()) {
      visit(child);
    }
  }
}

// Finds every test under `root`: Rust files under src-tauri/ and crates/, and
// *.test.ts and *.test.mjs files anywhere. Folders named fixtures,
// node_modules, target and dist are never scanned. A file that cannot be read
// is reported in `problems`.
export function findTests(root, problems = []) {
  const tests = [];
  const conditionalFiles = new Set();
  const conditionalPrefixes = [];
  walk(root, '', (file) => {
    const isRust = /^(?:src-tauri|crates)\//.test(file) && file.endsWith('.rs');
    const isJs = /\.test\.(?:ts|mjs)$/.test(file);
    if (!isRust && !isJs) return;
    const source = readFileSync(join(root, file), 'utf8').replace(/^﻿/, '');
    try {
      if (isJs) {
        tests.push(...findJsTests(source, file));
        return;
      }
      const result = findRustTests(source, file);
      tests.push(...result.tests);
      for (const module of result.conditionalModules) {
        const targets = conditionalModuleTargets(file, module);
        targets.files.forEach((target) => conditionalFiles.add(target));
        conditionalPrefixes.push(...targets.prefixes);
      }
    } catch (error) {
      problems.push({ file, line: 1, message: `Could not read the tests in this file: ${error.message}` });
    }
  });
  for (const test of tests) {
    if (test.kind !== 'rust') continue;
    if (conditionalFiles.has(test.file) || conditionalPrefixes.some((prefix) => test.file.startsWith(prefix))) {
      test.counted = false;
    }
  }
  return tests;
}

// ---------------------------------------------------------------------------
// Comparing (R11, R12)

function coverageProblems(requirements, tests, implemented = []) {
  const problems = [];
  const forced = new Set(implemented.map((id) => id.toUpperCase()));
  const counted = new Set(tests.filter((t) => t.counted && t.id).map((t) => t.id));
  for (const requirement of requirements.values()) {
    const isImplemented = requirement.status === 'Implemented' || forced.has(requirement.id.split('-')[0]);
    if (!isImplemented || requirement.kind !== 'R' || requirement.removed) continue;
    if (counted.has(requirement.id)) continue;
    const example = requirement.id.toLowerCase().replace('-', '_');
    problems.push({
      rule: 'R11',
      id: requirement.id,
      file: requirement.file,
      line: requirement.line,
      message: `${requirement.id} has no test. Its spec is checked as Implemented, so a test that always runs must be named after it, for example "${example}_...".`,
    });
  }
  for (const test of tests) {
    if (!test.id) continue;
    const requirement = requirements.get(test.id);
    if (requirement && !requirement.removed) continue;
    problems.push({
      rule: 'R12',
      id: test.id,
      test: test.name,
      file: test.file,
      line: test.line,
      message: requirement
        ? `Test "${test.name}" names ${test.id}, which is marked removed in ${requirement.file}.`
        : `Test "${test.name}" names ${test.id}, which no spec defines.`,
    });
  }
  return problems;
}

// Runs the whole check on `root`. Returns { problems, specs, tests }.
// options.implemented: spec IDs (such as "S001") to check as if Implemented.
export function scan(root, options = {}) {
  const { specs, requirements, problems } = readSpecs(root);
  const tests = findTests(root, problems);
  const all = [...problems, ...coverageProblems(requirements, tests, options.implemented ?? [])];
  all.sort((a, b) => (a.file === b.file ? a.line - b.line : a.file < b.file ? -1 : 1));
  return { problems: all, specs, tests };
}

// ---------------------------------------------------------------------------
// Command (R14): node scripts/check-specs.mjs [--implemented S001]... [root]
//
// Prints one line per problem in GitHub's annotation format, so a pull
// request shows each problem on its line, then a summary. Exits 1 if there are
// problems and 2 on a usage error.

const USAGE = 'Usage: node scripts/check-specs.mjs [--implemented SNNN]... [root]';

export function formatProblem(problem) {
  const title = problem.rule ? `Spec check S001-${problem.rule}` : 'Spec check';
  return `::error file=${escapeProperty(problem.file)},line=${problem.line},title=${escapeProperty(title)}::${escapeData(problem.message)}`;
}

function parseArguments(args) {
  const implemented = [];
  let root = null;
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (arg === '--implemented') {
      const id = args[index + 1];
      if (!id || !/^S\d{3}$/i.test(id)) return null;
      implemented.push(id.toUpperCase());
      index += 1;
    } else if (arg.startsWith('-') || root !== null) {
      return null;
    } else {
      root = arg;
    }
  }
  return { implemented, root: resolve(root ?? process.cwd()) };
}

if (isMain(import.meta)) {
  const parsed = parseArguments(process.argv.slice(2));
  if (!parsed) {
    console.error(USAGE);
    process.exitCode = 2;
  } else {
    const { problems, specs, tests } = scan(parsed.root, { implemented: parsed.implemented });
    for (const problem of problems) console.log(formatProblem(problem));
    if (problems.length) {
      console.log(`Spec check failed: ${problems.length} ${problems.length === 1 ? 'problem' : 'problems'}.`);
      process.exitCode = 1;
    } else {
      console.log(`Spec check passed: ${specs.length} specs, ${tests.length} tests.`);
    }
  }
}
