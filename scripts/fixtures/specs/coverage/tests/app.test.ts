// Fixture for the spec check. Never run: only read as text.
import { describe, expect, it, test } from 'vitest';

const onWindows = process.platform === 'win32';

test('s001_r1_covered', () => {
  expect(1).toBe(1);
});

test.skip('s001_r2_skipped', () => {});
test.skipIf(onWindows)('s001_r3_behind_skip_if', () => {});
test.todo('s001_r4_todo');
it.runIf(onWindows)('s001_r5_behind_run_if', () => {});

describe.skip('a skipped group', () => {
  test('s001_r6_inside_a_skipped_describe', () => {});
});

test('s001_r7_skips_itself_at_run_time', (context) => {
  if (!onWindows) context.skip();
  expect(true).toBe(true);
});

// s001_r8_named_only_in_a_comment
// test('s001_r9_commented_out', () => {});
/*
test('s001_r9_commented_out_in_a_block', () => {});
*/

test("s001_r10 first test, with a space after the ID", () => {});

test('s001_r1_not_r11', () => {});

test('s001_r13_names_a_removed_requirement', () => {});

test.each([1, 2])('s001_r20_table %i', (value) => {
  expect(value).toBeGreaterThan(0);
});

test('s001_n2_names_an_n_requirement', () => {});

test('s001_r99_unknown_requirement', () => {});
test('s009_r1_unknown_spec', () => {});
test.skip('s001_r98_skipped_but_unknown', () => {});
// test('s001_r97_commented_out_and_unknown', () => {});

test('s003_r1_still_named_after_superseded', () => {});
test('s003_r2_names_a_removed_requirement', () => {});

const text = "test('s001_r95_inside_a_string', () => {})";
const pattern = /test\('s001_r94_inside_a_regex'/;
const template = `
test('s001_r93_inside_a_template', () => {})
`;
test(`s001_n2_template_title ${text}`, () => {
  expect(pattern.test(template)).toBe(false);
});
