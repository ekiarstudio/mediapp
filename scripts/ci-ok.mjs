// The `ci-ok` CI job (S001-R10): passes only if every job it needs
// succeeded. One exception, as the plan says: the `commits` job runs only on
// pull requests, so it may be skipped on a push to main. On a manual run it
// is skipped too and ci-ok fails, so a manual run can never stand in for a
// pull request's commit check.
//
// Run (in CI): NEEDS='${{ toJSON(needs) }}' EVENT=<event name> node scripts/ci-ok.mjs

import { isMain } from './is-main.mjs';

// Jobs that may be skipped, and the events on which they may.
const MAY_SKIP = { commits: (event) => event === 'push' };

// Returns one line per job that did not pass; none means ci-ok passes.
export function ciOkProblems(needs, event) {
  const jobs = Object.entries(needs ?? {});
  if (jobs.length === 0) return ['ci-ok needs no job; it must need every other job in the workflow.'];
  const problems = [];
  for (const [job, { result } = {}] of jobs) {
    if (result === 'success') continue;
    if (result === 'skipped' && MAY_SKIP[job]?.(event)) continue;
    problems.push(`${job}: ${result ?? 'no result'}`);
  }
  return problems;
}

if (isMain(import.meta)) {
  let needs;
  try {
    needs = JSON.parse(process.env.NEEDS ?? '');
  } catch {
    console.error('ci-ok: NEEDS is not the JSON of the needs context.');
    process.exit(1);
  }
  const problems = ciOkProblems(needs, process.env.EVENT ?? '');
  for (const problem of problems) console.log(`::error title=ci-ok::${problem}`);
  if (problems.length) process.exit(1);
  console.log(`ci-ok: all ${Object.keys(needs).length} jobs passed.`);
}
