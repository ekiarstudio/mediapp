import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { parse } from 'yaml';
import { ciOkProblems } from '../../scripts/ci-ok.mjs';

const root = join(import.meta.dirname, '..', '..');
const folder = join(root, '.github', 'workflows');
const read = (path: string) => readFileSync(path, 'utf8');

interface Step {
  name?: string;
  uses?: string;
  run?: string;
  if?: string;
  shell?: string;
  with?: Record<string, unknown>;
  env?: Record<string, string>;
}
interface Job {
  name?: string;
  'runs-on': string;
  if?: string;
  needs?: string[];
  strategy?: { 'fail-fast'?: boolean; matrix?: { os?: string[] } };
  permissions?: Record<string, string> | string;
  steps: Step[];
}
interface Workflow {
  on: Record<string, unknown>;
  permissions: Record<string, string> | string;
  jobs: Record<string, Job>;
}

const files = readdirSync(folder).filter((file) => /\.ya?ml$/.test(file));
const ci = parse(read(join(folder, 'ci.yml'))) as Workflow;
const runs = (job: Job) => job.steps.map((step) => step.run ?? '').join('\n');
const lines = (job: Job) =>
  runs(job)
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean);

test('s001_r8_ci_runs_checks_and_tests_on_three_systems', () => {
  // Every pull request, with no path or branch filter, so a change to the
  // documents runs everything too.
  expect(Object.keys(ci.on)).toContain('pull_request');
  expect(ci.on.pull_request ?? null).toBeNull();

  // One job on the three systems, which do not stop each other on failure,
  // runs the setup, the checks and the tests.
  const job = ci.jobs['build-test'];
  expect(job['runs-on']).toBe('${{ matrix.os }}');
  expect(job.strategy?.['fail-fast']).toBe(false);
  expect([...(job.strategy?.matrix?.os ?? [])].sort()).toEqual(['macos-latest', 'ubuntu-latest', 'windows-latest']);
  // These steps run on every system, every time.
  for (const command of ['npm run specs', 'npm run check', 'npm test']) {
    const step = job.steps.find((candidate) => candidate.run === command);
    expect(step, command).toBeDefined();
    expect(step?.if, command).toBeUndefined();
  }
  const steps = lines(job);
  expect(steps).toContain('npm run check');
  expect(steps).toContain('npm test');
  expect(steps.indexOf('npm run check')).toBeLessThan(steps.indexOf('npm test'));
  // Windows runs the real setup file; the others run its steps.
  expect(job.steps.find((step) => step.run === 'setup.cmd')).toMatchObject({
    shell: 'cmd',
    if: "runner.os == 'Windows'",
  });
  for (const step of ['node scripts/doctor.mjs', 'npm ci', 'cargo fetch --locked', 'npm run interface:build']) {
    expect(steps, step).toContain(step);
  }

  // CI uses the lowest supported Node, to keep the minimum honest.
  const minimum = /^>=(\d+\.\d+\.\d+)/.exec(
    JSON.parse(read(join(root, 'scripts', 'tool-versions.json'))).node.range,
  )![1];
  for (const [name, each] of Object.entries(ci.jobs)) {
    for (const step of each.steps.filter((candidate) => candidate.uses?.startsWith('actions/setup-node@'))) {
      expect(String(step.with?.['node-version']), name).toBe(minimum);
    }
  }
});

test('s001_r9_ci_uses_no_secrets', () => {
  expect(files.length).toBeGreaterThan(0);
  for (const file of files) {
    const text = read(join(folder, file));
    const workflow = parse(text) as Workflow;
    // Only these triggers: never pull_request_target, which runs with write
    // access on code from a fork.
    for (const trigger of Object.keys(workflow.on)) {
      expect(['pull_request', 'push', 'workflow_dispatch'], `${file}: ${trigger}`).toContain(trigger);
    }
    // Read-only at the top, and no job widens it.
    expect(workflow.permissions, file).toEqual({ contents: 'read' });
    for (const [name, job] of Object.entries(workflow.jobs)) {
      if (job.permissions === undefined) continue;
      const values = typeof job.permissions === 'string' ? [job.permissions] : Object.values(job.permissions);
      for (const value of values) expect(['read', 'none', 'read-all'], `${file}: ${name}`).toContain(value);
    }
    // Checkouts keep no credentials.
    for (const [name, job] of Object.entries(workflow.jobs)) {
      for (const step of job.steps.filter((candidate) => candidate.uses?.startsWith('actions/checkout@'))) {
        expect(step.with?.['persist-credentials'], `${file}: ${name}`).toBe(false);
      }
    }
    // No secret in any form: the secrets context, the token, or a step that
    // inherits secrets.
    expect(text, file).not.toMatch(/secrets|github\.token|GITHUB_TOKEN|pull_request_target/i);
  }
});

test('s001_r10_ci_ok_gates_every_job', () => {
  const gate = ci.jobs['ci-ok'];
  // Nothing turns a failure into success before ci-ok sees it.
  for (const file of files) {
    expect(read(join(folder, file)), file).not.toMatch(/continue-on-error/);
  }
  // It runs even when a job it needs failed or was skipped, so it can fail.
  expect(gate.if).toBe('always()');
  const others = Object.keys(ci.jobs).filter((name) => name !== 'ci-ok');
  expect([...(gate.needs ?? [])].sort()).toEqual(others.sort());
  const step = gate.steps.find((candidate) => candidate.run === 'node scripts/ci-ok.mjs');
  expect(step?.env).toEqual({ NEEDS: '${{ toJSON(needs) }}', EVENT: '${{ github.event_name }}' });
  // The commit check runs on pull requests only, the one job that may be
  // skipped.
  expect(ci.jobs.commits.if).toBe("github.event_name == 'pull_request'");
  for (const [name, job] of Object.entries(ci.jobs)) {
    if (name !== 'commits' && name !== 'ci-ok') expect(job.if, name).toBeUndefined();
  }

  // The rule ci-ok applies.
  const all = (result: string) => Object.fromEntries(others.map((name) => [name, { result }]));
  expect(ciOkProblems(all('success'), 'pull_request')).toEqual([]);
  expect(ciOkProblems({ ...all('success'), commits: { result: 'skipped' } }, 'push')).toEqual([]);
  // A manual run skips the commit check, so it cannot turn ci-ok green.
  expect(ciOkProblems({ ...all('success'), commits: { result: 'skipped' } }, 'workflow_dispatch')).toEqual([
    'commits: skipped',
  ]);
  expect(ciOkProblems({ ...all('success'), commits: { result: 'skipped' } }, 'pull_request')).toEqual([
    'commits: skipped',
  ]);
  expect(ciOkProblems({ ...all('success'), offline: { result: 'skipped' } }, 'push')).toEqual(['offline: skipped']);
  expect(ciOkProblems({ ...all('success'), 'build-test': { result: 'failure' } }, 'push')).toEqual([
    'build-test: failure',
  ]);
  expect(ciOkProblems({ ...all('success'), licenses: { result: 'cancelled' } }, 'pull_request')).toEqual([
    'licenses: cancelled',
  ]);
  expect(ciOkProblems({}, 'push')).toHaveLength(1);
});

test('s001_r14_spec_check_runs_in_ci_and_locally', () => {
  // The workflow runs the same command as a contributor, in a job ci-ok needs.
  const pkg = JSON.parse(read(join(root, 'package.json')));
  expect(pkg.scripts.specs).toBe('node scripts/check-specs.mjs');
  const jobs = Object.entries(ci.jobs).filter(([, job]) => lines(job).includes('npm run specs'));
  expect(jobs.length).toBeGreaterThan(0);
  for (const [name] of jobs) expect(ci.jobs['ci-ok'].needs, name).toContain(name);
});

test('s001_r7_offline_run_is_the_full_test_run', () => {
  // The offline job sets up with the network, proves the namespace has none,
  // then runs the whole test run inside it.
  const job = ci.jobs.offline;
  const steps = lines(job);
  for (const step of ['npm ci', 'cargo fetch --locked', 'npm run interface:build']) expect(steps, step).toContain(step);
  const probe = job.steps.find((step) => step.run?.includes('curl'));
  expect(probe?.run).toMatch(/^if sudo unshare --net -- curl /);
  const test = job.steps.find((step) => step.run?.includes('npm run test:offline'));
  expect(test?.run).toMatch(/^sudo --preserve-env unshare --net .* -- env .* npm run test:offline$/);
  expect(job.steps.indexOf(probe!)).toBeLessThan(job.steps.indexOf(test!));
  expect(probe?.if).toBeUndefined();
  expect(test?.if).toBeUndefined();
  // The probe fails the job when the network is reachable.
  expect(probe?.run).toContain('exit 1');
  expect(job['runs-on']).toBe('ubuntu-latest');
});

test('s001_r17_licence_job_uses_the_pinned_cargo_deny', () => {
  const minimum = JSON.parse(read(join(root, 'scripts', 'tool-versions.json'))).cargoDeny.minimum;
  const steps = lines(ci.jobs.licenses);
  expect(steps).toContain(`cargo install cargo-deny@${minimum} --locked`);
  expect(steps).toContain('npm run licenses');
  expect(steps).toContain('git diff --exit-code -- third_party/inventory.json');
});
