// Fixture for the spec check. Never run: only read as text.
import { describe, test } from 'vitest';

declare const p: string, q: string, r: string, s: string, suffix: string, onWindows: boolean;
declare function f(n: number): number;

const cleaned = `${p.replace(/\/\//g, '/')}${q.replace(/'/g, '')}${r.replace(/`/g, '')}${s.replace(/\{/g, '')}`;
test('s001_r25_after_regex_in_template', () => {});
test('s001_r92_after_template', () => {});

test('s001_r26_options_skip', { skip: true }, () => {});
test('s001_r27_options_todo', { todo: true }, () => {});
describe('a group skipped by its options', { skip: true }, () => {
  test('s001_r28_in_options_skipped_group', () => {});
});
test('s001_r29_options_not_skipped', { skip: false, timeout: 5000 }, () => {});

test('s001_r3' + '0_concatenated', () => {});
test(`s001_r30${suffix}`, () => {});

describe.skip('skipped, with a postfix increment', () => {
  let i = 0;
  const h = i++ / 2 + f(i / 3);
  test('s001_r31_inside_skipped_after_postfix', () => {});
});

class Runner {
  #test(name: string, body: () => void) {}
  run() {
    this.#test('s001_r32_private_method', () => {});
  }
}

test.fails('s001_r33_expected_to_fail', () => {});
test('s001_r33_fails_option', { fails: true }, () => {});

if (onWindows) {
  test('s001_r34_in_an_if_block', () => {});
}
if (onWindows) test('s001_r34_after_if', () => {});
for (const value of [1]) test('s001_r34_in_a_for', () => {});
onWindows && test('s001_r34_after_and', () => {});
onWindows ? test('s001_r34_in_a_ternary', () => {}) : null;

describe('outer', () => {
  describe('inner', function () {
    test('s001_r35_nested_groups', () => {});
  });
});

test('s001_r36_escaped', () => {});

void cleaned;
void Runner;
