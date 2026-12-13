import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterAll, describe, expect, test } from 'vitest';
import { checkMessage, checkRange } from '../../scripts/check-commits.mjs';

const root = join(import.meta.dirname, '..', '..');
const script = join(root, 'scripts', 'check-commits.mjs');
const rulesOf = (message) => checkMessage(message).map((problem) => problem.rule);
const body = (...lines) => ['Add a feature', '', 'Some explanation.', '', ...lines].join('\n');

describe('commit check: messages', () => {
  test('s001_r18_ai_coauthor_fails', () => {
    for (const trailer of [
      'Co-Authored-By: Claude <noreply@anthropic.com>',
      'Co-authored-by: Claude Opus 5.5 <someone@example.com>',
      'co-authored-by: CLAUDE SONNET 4.6 <x@example.com>',
      'Co-authored-by: GitHub Copilot <helper@example.com>',
      'Co-authored-by: Jane <jane@openai.com>',
      'Co-authored-by: Jane <jane@mail.anthropic.com>',
      'Co-authored-by: Copilot <198982749+Copilot@users.noreply.github.com>',
      'Co-authored-by: helper <12345+devin-ai-integration[bot]@users.noreply.github.com>',
      'Co-authored-by: helper <claude[bot]@users.noreply.github.com>',
      'Co-authored-by: GPT-5 <a@example.com>',
      'Co-authored-by: Gemini 3 Pro <a@example.com>',
      // Every address in the value is checked, however it is written.
      'Co-authored-by: Helper noreply@anthropic.com',
      'Co-authored-by: Helper <noreply@anthropic.com> <a@example.com>',
      'Co-authored-by: Helper <a@example.com> <noreply@anthropic.com>',
      'Co-authored-by: Helper <noreply@anthropic.com> (AI)',
      'Co-authored-by: Helper <noreply@anthropic.com>.',
      'Co-authored-by: Helper <noreply@anthropic.com.>',
      'Co-authored-by: Helper [noreply@ANTHROPIC.com]',
      'Co-authored-by : Helper\t<noreply@anthropic.com>',
      // Tools added after the review.
      'Co-authored-by: Amp <amp@ampcode.com>',
      'Co-authored-by: openhands <openhands@all-hands.dev>',
      'Co-authored-by: factory-droid[bot] <138933559+factory-droid[bot]@users.noreply.github.com>',
      // Bot accounts in brackets or with mailto:.
      'Co-authored-by: Helper [12345+claude[bot]@users.noreply.github.com]',
      'Co-authored-by: Helper <mailto:claude[bot]@users.noreply.github.com>',
      'Co-authored-by: Helper mailto:noreply@anthropic.com',
      // The name is what is left without the addresses and their punctuation.
      'Co-authored-by: Claude (a@example.com)',
      'Co-authored-by: Claude "a@example.com"',
      'Co-authored-by: Claude, a@example.com',
      'Co-authored-by: <a@example.com> Claude',
      'Co-authored-by: Claude<a@example.com>',
      'Co-authored-by: "Claude" <a@example.com>',
    ]) {
      expect(rulesOf(body(trailer)), trailer).toEqual(['ai-coauthor']);
    }
    // A folded trailer: git joins the indented line onto the one above.
    expect(rulesOf(body('Co-authored-by: Helper', ' <noreply@anthropic.com>'))).toEqual(['ai-coauthor']);
    expect(
      rulesOf(body('Reviewed-by: Ana <ana@example.com>', 'Co-authored-by: Helper', '\t<noreply@anthropic.com>')),
    ).toEqual(['ai-coauthor']);
    // An indented co-author line is checked on its own, even when git would
    // fold it into the trailer above.
    expect(
      rulesOf(body('Reviewed-by: Ana <ana@example.com>', '  Co-authored-by: Claude <noreply@anthropic.com>')),
    ).toEqual(['ai-coauthor']);
    expect(
      rulesOf(
        'Add the player\n\nSee: docs\n  Co-authored-by: Claude <noreply@anthropic.com>\n\nSigned-off-by: Ana <ana@example.com>\n',
      ),
    ).toEqual(['ai-coauthor']);
    // CRLF line ends.
    expect(rulesOf('Add a feature\r\n\r\nCo-authored-by: Claude <noreply@anthropic.com>\r\n')).toEqual(['ai-coauthor']);
    // git accepts any amount of space before the colon, and so does the check.
    expect(rulesOf(body(`Co-authored-by${' '.repeat(300)}: Claude <noreply@anthropic.com>`))).toEqual(['ai-coauthor']);
    expect(
      rulesOf(
        body('Reviewed-by: Ana <ana@example.com>', `${' '.repeat(300)}Co-authored-by: Claude <noreply@anthropic.com>`),
      ),
    ).toEqual(['ai-coauthor']);
    // One attribution is reported once, even when it is folded into another trailer.
    expect(
      rulesOf('Add\n\nCo-authored-by: Ana <ana@example.com>\n  Co-authored-by: Claude <noreply@anthropic.com>\n'),
    ).toEqual(['ai-coauthor']);
  });

  test('s001_r18_session_trailer_fails', () => {
    for (const trailer of ['Claude-Session: 1234abcd', 'codex-session: x', 'Agent-Session:abc']) {
      expect(rulesOf(body(trailer)), trailer).toEqual(['session-trailer']);
    }
    expect(rulesOf('Add a feature\n\nClaude-Session: 1234')).toEqual(['session-trailer']);
    expect(rulesOf(body('Reviewed-by: Ana <ana@example.com>', 'Claude-Session: 1234'))).toEqual(['session-trailer']);
    // git ignores trailing comment lines when it finds the trailer block.
    expect(rulesOf('Add\n\nClaude-Session: x\n\n# Please enter the commit message\n')).toEqual(['session-trailer']);
    expect(rulesOf('Add\n\nClaude-Session: x\n# comment\n\n\n')).toEqual(['session-trailer']);
    expect(rulesOf(body(`Claude-Session${' '.repeat(300)}: abc`))).toEqual(['session-trailer']);
    // git also reads a key that starts with a hyphen.
    expect(rulesOf(body('-Claude-Session: abc'))).toEqual(['session-trailer']);
    // A session trailer with an indented co-author line folded into it.
    expect(rulesOf('Add\n\nClaude-Session: x\n  Co-authored-by: Claude <noreply@anthropic.com>\n')).toEqual([
      'ai-coauthor',
      'session-trailer',
    ]);
  });

  test('s001_r18_generated_line_fails', () => {
    for (const line of [
      '🤖 Generated with [Claude Code](https://claude.com/claude-code)',
      'Generated by ChatGPT',
      '- generated with GitHub Copilot',
      '> Generated with the help of Cursor',
      '**Generated by Gemini**',
    ]) {
      expect(rulesOf(body(line)), line).toEqual(['generated-line']);
    }
    // An indented line under a body heading is still its own line.
    expect(
      rulesOf('Add the player\n\nNotes:\n    Generated with Claude Code\n\nSigned-off-by: Ana <ana@example.com>\n'),
    ).toEqual(['generated-line']);
    expect(
      rulesOf(body('Changes: player', '  🤖 Generated with [Claude Code](https://claude.com/claude-code)')),
    ).toEqual(['generated-line']);
  });

  test('s001_r18_human_coauthor_passes', () => {
    for (const trailer of [
      'Co-authored-by: Claude Martin <claude.martin@example.com>',
      'Co-authored-by: Ana Copilot-Ruiz <ana@example.com>',
      'Co-authored-by: Jules Verne <jules@example.org>',
      'Co-authored-by: Ana <ana@anthropic.com.example.org>',
      'Co-authored-by: Pat <12345+patcodes@users.noreply.github.com>',
      // People whose GitHub login is a product name: only the bot accounts fail.
      'Co-authored-by: Pat <claude@users.noreply.github.com>',
      'Co-authored-by: Pat <123+cursor@users.noreply.github.com>',
      'Co-authored-by: Pat <copilot@users.noreply.github.com>',
    ]) {
      expect(rulesOf(body(trailer)), trailer).toEqual([]);
    }
  });

  test('s001_r18_generated_mid_sentence_passes', () => {
    for (const line of [
      'The inventory is generated with cargo metadata.',
      'This file was generated by Claude Martin last year.',
      'Generated with cargo metadata and npm.',
      'Reviewed-by: Ana <ana@example.com>',
    ]) {
      expect(rulesOf(body(line)), line).toEqual([]);
    }
    // "-session:" outside the trailer block is ordinary text.
    expect(rulesOf('media-session: keep playback state\n\nBody.')).toEqual([]);
    expect(rulesOf('Fix login\n\nweb-session: drop stale cookies\n\nReviewed-by: Ana <ana@example.com>')).toEqual([]);
    // Audio wording that happens to contain a short tool name.
    expect(rulesOf(body('Generated with amp envelope data from FFmpeg.'))).toEqual([]);
  });

  test('s001_r18_long_messages_are_checked_quickly', () => {
    const MB = 1024 * 1024;
    const messages = [
      body(`Co-authored-by: a${' '.repeat(MB / 2)}b${' '.repeat(MB / 2)}x`),
      body(`Co-authored-by: ${'a@'.repeat(MB / 2)}`),
      body(`Co-authored-by: ${Array.from({ length: 100000 }, (_, i) => `u${i}@e.org`).join(' ')}`),
      body(`Co-authored-by: ${'<'.repeat(MB)}`),
      body(`Generated with ${'x '.repeat(MB / 2)}`),
      body(`Claude-Session${'-'.repeat(MB)}`),
      // Folded lines in a trailer block.
      `Add\n\na: b${'\n b'.repeat(MB / 3)}`,
      `Add\n\n${'Co-authored-by: Ana <ana@example.com>\n'.repeat(MB / 40)}`,
      `Add\n\nCo-authored-by: Ana <ana@example.com>\n${'  Co-authored-by: Ana <ana@example.com>\n'.repeat(MB / 40)}`,
      // One long address token full of characters that are trimmed.
      body(`Co-authored-by: x a@b${'!'.repeat(MB)}c`),
      body(`Co-authored-by: x a@b${']'.repeat(MB)}`),
      body(`Co-authored-by: x a@${'.'.repeat(MB)}x`),
      body(`Co-authored-by: x ${'['.repeat(MB / 2)}a@b${']'.repeat(MB / 2)}`),
      body(`Co-authored-by${' '.repeat(MB)}`),
      body(`${' '.repeat(MB)}Co-authored-by: Claude`),
    ];
    for (const message of messages) {
      const started = performance.now();
      checkMessage(message);
      expect(performance.now() - started, message.slice(0, 40)).toBeLessThan(2000);
    }
  });
});

// These tests start many git processes; under a full parallel run they can
// pass the default five seconds.
describe('commit check: commits', { timeout: 30_000 }, () => {
  const repo = mkdtempSync(join(tmpdir(), 'mediapp-commits-'));
  const CONFIG = [
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.com',
    '-c',
    'commit.gpgsign=false',
    '-c',
    'core.hooksPath=',
  ];
  const run = (args, input) => {
    const result = spawnSync('git', [...CONFIG, ...args], { cwd: repo, encoding: 'utf8', input });
    if (result.status !== 0) throw new Error(result.stderr);
    return result.stdout.trim();
  };
  const git = (...args) => run(args);
  let counter = 0;
  // git commit -F - reads the message from stdin; verbatim keeps CR and 0x1E.
  const commitWith = (message) => {
    counter += 1;
    writeFileSync(join(repo, `file${counter}.txt`), String(counter));
    git('add', '.');
    run(['commit', '-q', '--cleanup=verbatim', '-F', '-'], message);
    return git('rev-parse', '--short', 'HEAD');
  };
  git('init', '-q', '-b', 'main');
  const base = commitWith('Start');
  const bad1 = commitWith('Add the first part\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n');
  const good = commitWith('Add the second part\n\nWritten by hand.\n');
  const bad2 = commitWith(
    'Add the third part\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\nClaude-Session: abc\n',
  );
  // 0x1E in a message must not hide the lines after it.
  const bad3 = commitWith('Add the player\x1e\n\nCo-authored-by: Claude <noreply@anthropic.com>\n');
  const bad4 = commitWith('Añade el reproductor\r\n\r\nCo-authored-by: Claude <noreply@anthropic.com>\r\n');
  const end = git('rev-parse', '--short', 'HEAD');

  // A pull request: a feature branch merged into main with --no-ff.
  git('checkout', '-q', '-b', 'feature');
  const featureBad = commitWith('Add the feature\n\nCo-authored-by: GitHub Copilot <helper@example.com>\n');
  const featureGood = commitWith('Polish the feature\n');
  git('checkout', '-q', 'main');
  // git merge cannot read a message from stdin; give it a file outside the tree.
  const mergeMessage = join(repo, '.git', 'MERGE_TEST_MSG');
  writeFileSync(mergeMessage, 'Merge feature\n\nClaude-Session: merge\n');
  git('merge', '-q', '--no-ff', '--cleanup=verbatim', '-F', mergeMessage, 'feature');
  const merge = git('rev-parse', '--short', 'HEAD');

  afterAll(() => rmSync(repo, { recursive: true, force: true }));

  test('s001_r18_names_each_commit', () => {
    const result = checkRange(`${base}..${end}`, { cwd: repo });
    expect(result.error).toBeNull();
    expect(result.commits).toHaveLength(5);
    const named = result.problems.map((problem) => [problem.short, problem.subject, problem.rule]);
    expect(named).toEqual([
      [bad1, 'Add the first part', 'ai-coauthor'],
      [bad2, 'Add the third part', 'generated-line'],
      [bad2, 'Add the third part', 'session-trailer'],
      [bad3, 'Add the player\x1e', 'ai-coauthor'],
      [bad4, 'Añade el reproductor', 'ai-coauthor'],
    ]);
    expect(named.some(([short]) => short === good)).toBe(false);

    const command = spawnSync(process.execPath, [script, `${base}..${end}`], { cwd: repo, encoding: 'utf8' });
    expect(command.status).toBe(1);
    expect(command.stdout).toContain(`${bad1} "Add the first part"`);
    expect(command.stdout).toContain(`${bad2} "Add the third part"`);
    expect(command.stdout).toContain(`${bad4} "Añade el reproductor"`);
    expect(command.stdout).not.toContain(good);

    const clean = spawnSync(process.execPath, [script, `${bad1}..${good}`], { cwd: repo, encoding: 'utf8' });
    expect(clean.status, clean.stdout + clean.stderr).toBe(0);
  });

  test('s001_r18_checks_merge_commits_and_the_default_range', () => {
    // A merge commit is checked like any other.
    const merged = checkRange(`${end}..${merge}`, { cwd: repo });
    expect(merged.problems.map((problem) => [problem.short, problem.rule])).toEqual([
      [featureBad, 'ai-coauthor'],
      [merge, 'session-trailer'],
    ]);
    // With no range, the command checks what the merge commit brings in:
    // HEAD^1..HEAD^2, the feature's commits.
    const command = spawnSync(process.execPath, [script], { cwd: repo, encoding: 'utf8' });
    expect(command.status).toBe(1);
    expect(command.stdout).toContain(`${featureBad} "Add the feature"`);
    expect(command.stdout).not.toContain(featureGood);
    expect(command.stdout).toContain('2 commit(s)');
  });

  test('s001_r18_bad_or_empty_range_fails', () => {
    const missing = checkRange('no-such-ref..HEAD', { cwd: repo });
    expect(missing.error).toMatch(/git/i);
    const empty = checkRange('HEAD..HEAD', { cwd: repo });
    expect(empty.error).toMatch(/no commits/i);

    for (const range of ['no-such-ref..HEAD', 'HEAD..HEAD']) {
      const command = spawnSync(process.execPath, [script, range], { cwd: repo, encoding: 'utf8' });
      expect(command.status, range).toBe(1);
    }
    // The default range needs a merge commit; a plain commit has no ^2.
    const noMerge = spawnSync(process.execPath, [script, `${good}^1..${good}^2`], { cwd: repo, encoding: 'utf8' });
    expect(noMerge.status).toBe(1);
  });

  test('s001_r18_shallow_clone_or_octopus_merge_fails', () => {
    const copies = mkdtempSync(join(tmpdir(), 'mediapp-commits-copies-'));
    try {
      const url = pathToFileURL(repo).href;
      // A shallow clone would cut the range short.
      const shallow = join(copies, 'shallow');
      run(['clone', '-q', '--depth', '2', url, shallow]);
      const cut = checkRange('HEAD^1..HEAD^2', { cwd: shallow });
      expect(cut.error).toMatch(/shallow/);
      // The default range reads two parents; with more, the command stops.
      const full = join(copies, 'full');
      run(['clone', '-q', url, full]);
      const inFull = (...args) => {
        const result = spawnSync('git', [...CONFIG, ...args], { cwd: full, encoding: 'utf8' });
        if (result.status !== 0) throw new Error(result.stderr);
      };
      inFull('checkout', '-q', '-b', 'a', `${end}`);
      inFull('commit', '-q', '--allow-empty', '-m', 'A');
      inFull('checkout', '-q', '-b', 'b', `${end}`);
      inFull('commit', '-q', '--allow-empty', '-m', 'B\n\nCo-authored-by: Claude <noreply@anthropic.com>');
      inFull('checkout', '-q', '-b', 'c', `${end}`);
      inFull('commit', '-q', '--allow-empty', '-m', 'C');
      inFull('checkout', '-q', 'a');
      inFull('merge', '-q', '--no-ff', '-m', 'Octopus', 'b', 'c');
      const command = spawnSync(process.execPath, [script], { cwd: full, encoding: 'utf8' });
      expect(command.status).toBe(1);
      expect(command.stdout).toMatch(/more than two parents/);
    } finally {
      rmSync(copies, { recursive: true, force: true });
    }
  });
});
