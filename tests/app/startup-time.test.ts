import { expect, test } from 'vitest';
import { LIMIT_MS, RUNS, summarize, summaryText } from './startup-time.ts';

test('s001_n3_startup_summary_reports_first_and_median', () => {
  // Five starts, a 60 s limit (plan, "CI").
  expect(RUNS).toBe(5);
  expect(LIMIT_MS).toBe(60_000);
  // The first start apart; the median of the other four.
  expect(summarize([900, 400, 100, 300, 200])).toEqual({ first: 900, median: 250 });
  expect(summarize([500, 300, 100, 200])).toEqual({ first: 500, median: 200 });
  const text = summaryText([1234, 400, 100, 300, 200]);
  expect(text).toContain('| First | 1.23 s |');
  expect(text).toContain('| Median of the next 4 | 0.25 s |');
});
