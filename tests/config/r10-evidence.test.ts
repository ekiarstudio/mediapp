import { expect, test } from 'vitest';

// Evidence for S001-R10 only: this test fails on purpose, so the pull request
// that adds it shows ci-ok failing and the merge blocked. Never merged.
test('deliberately failing test for the R10 evidence', () => {
  expect(1 + 1).toBe(3);
});
