// English (United States) texts. This file defines the keys; es.ts must
// have the same ones (S002-R11).
export const en = {
  'sidebar.label': 'Main sections',
  'group.make': 'Make',
  'group.organize': 'Organize',
  'group.automate': 'Automate',
  'entry.quick-drop': 'Quick Drop',
  'entry.tools': 'Tools',
  'entry.projects': 'Projects',
  'entry.library': 'Library',
  'entry.workflows': 'Workflows',
  'entry.queue': 'Queue',
  'entry.engines': 'Engines',
  'entry.settings': 'Settings',
  'version.label': 'Version',
  'settings.title': 'Settings',
  'settings.appearance': 'Appearance',
  'settings.theme': 'Theme',
  'settings.theme.system': 'System',
  'settings.theme.light': 'Light',
  'settings.theme.dark': 'Dark',
  'settings.colour': 'Color',
  'settings.colour.violet': 'Violet',
  'settings.colour.orange': 'Orange',
  'settings.language': 'Language',
  // The close question (S003-R25). {count} is the number of jobs.
  'closeQuestion.title': 'Work in progress',
  'closeQuestion.one': '{count} job is still waiting or running. Cancel it and quit?',
  'closeQuestion.other': '{count} jobs are still waiting or running. Cancel them and quit?',
  'closeQuestion.finished': 'The work has finished. Quit now?',
  'closeQuestion.cancelAndQuit': 'Cancel and quit',
  'closeQuestion.quit': 'Quit',
  'closeQuestion.keep': 'Keep working',
  // Why a job failed (S003-R21). {step} is the step, {file} the file and
  // {reason} one of the reasons below.
  'failure.withFile': 'The step “{step}” failed with {file}: {reason}.',
  'failure.withoutFile': 'The step “{step}” failed: {reason}.',
  'failure.reason.file-not-found': 'the file was not found',
  'failure.reason.cannot-read': 'the file cannot be read',
  'failure.reason.no-space': 'there is not enough space',
  'failure.reason.cannot-write': 'the folder cannot be written to',
  'failure.reason.engine-stopped': 'the engine stopped',
  'failure.reason.other': 'something else went wrong',
};

export type TextKey = keyof typeof en;
