// The shared values every screen is built from (S002-R34). Colours exist in
// four looks, two themes by two colours (S002-R7); every other value is
// shared by all four. Screens use these only through the CSS properties that
// look.ts writes, never as literals.

export type Theme = 'light' | 'dark';
export type Colour = 'violet' | 'orange';
export type LookName = `${Colour}-${Theme}`;

export const COLOUR_NAMES = [
  'background',
  'sidebar',
  'surface',
  'surface-raised',
  'divider',
  'control-border',
  'text',
  'text-muted',
  'accent',
  'on-accent',
  'focus',
  'current-entry',
  // Added by spec 010: the tint of the drop place when files are over it,
  // the text colours of a finished and a failed job, and the progress bar.
  'ready',
  'done',
  'failed',
  'progress-track',
  'progress-bar',
] as const;
export type ColourName = (typeof COLOUR_NAMES)[number];

// Starting point: part 2 of docs/plan/combined.html. Changed where a pair
// failed WCAG 2.2 AA (S002-N1): the control borders (the mockup's outlines
// were 1.1 to 1.6 to 1) and the orange accent in the light theme (#ff6718
// was 2.4 to 2.9 to 1 on the light surfaces; now #c94c0c, with white text
// on it). "divider" keeps the soft mockup line: it separates areas and
// identifies no control, so it has no contrast minimum.
export const colours: Record<LookName, Record<ColourName, string>> = {
  'violet-light': {
    background: '#f5f4fc',
    sidebar: '#eceaf8',
    surface: '#ffffff',
    'surface-raised': '#f6f5fd',
    divider: '#e2e0f0',
    'control-border': '#857f9f',
    text: '#1d1b2e',
    'text-muted': '#625f7a',
    accent: '#6246ea',
    'on-accent': '#ffffff',
    focus: '#6246ea',
    'current-entry': '#ffffff',
    ready: '#ebe7ff',
    done: '#1b6b3a',
    failed: '#b3261e',
    'progress-track': '#d9d5ee',
    'progress-bar': '#6246ea',
  },
  'violet-dark': {
    background: '#151422',
    sidebar: '#1a192a',
    surface: '#211f35',
    'surface-raised': '#292741',
    divider: '#353252',
    'control-border': '#7d78a6',
    text: '#f3f1ff',
    'text-muted': '#aeaac8',
    accent: '#a998ff',
    'on-accent': '#150f3a',
    focus: '#a998ff',
    'current-entry': '#292741',
    ready: '#2d2858',
    done: '#7fdca6',
    failed: '#ff9188',
    'progress-track': '#3a3760',
    'progress-bar': '#a998ff',
  },
  'orange-light': {
    background: '#f7f1e9',
    sidebar: '#efe6da',
    surface: '#fffcf8',
    'surface-raised': '#f8f0e5',
    divider: '#e7d8c7',
    'control-border': '#967d6b',
    text: '#2b1d19',
    'text-muted': '#6b5446',
    accent: '#c94c0c',
    'on-accent': '#ffffff',
    focus: '#c94c0c',
    'current-entry': '#fffcf8',
    ready: '#fde8d8',
    done: '#1b6b3a',
    failed: '#b3261e',
    'progress-track': '#e3d3c1',
    'progress-bar': '#c94c0c',
  },
  'orange-dark': {
    background: '#14100d',
    sidebar: '#1a1411',
    surface: '#221a16',
    'surface-raised': '#2b211b',
    divider: '#43342a',
    'control-border': '#8f7969',
    text: '#fbf2e8',
    'text-muted': '#cdb9a9',
    accent: '#ff6718',
    'on-accent': '#1f0e06',
    focus: '#ff6718',
    'current-entry': '#2b211b',
    ready: '#3a2417',
    done: '#7fdca6',
    failed: '#ff9188',
    'progress-track': '#4a3a2f',
    'progress-bar': '#ff6718',
  },
};

// The shade behind a modal dialog, such as the close question (S003-N3):
// the look's darkest tone, part transparent, so the page shows through
// dimmed. It carries no text and marks no control, so it has no contrast
// minimum; the dialog on it uses the pairs below.
export const scrims: Record<LookName, string> = {
  'violet-light': '#1d1b2e73',
  'violet-dark': '#07060dbf',
  'orange-light': '#2b1d1973',
  'orange-dark': '#060403bf',
};

// Every pair of colours used together (S002-N1). "text" needs 4.5 to 1,
// "large" (large text) and "non-text" (a control's boundary, the selected
// mark, the focus mark) need 3 to 1.
export type PairKind = 'text' | 'large' | 'non-text';
export type Pair = { foreground: ColourName; background: ColourName; kind: PairKind };

const SURFACES: ColourName[] = ['background', 'sidebar', 'surface', 'surface-raised', 'current-entry', 'ready'];
export const pairs: Pair[] = [
  ...SURFACES.flatMap((background): Pair[] => [
    { foreground: 'text', background, kind: 'text' },
    { foreground: 'text-muted', background, kind: 'text' },
    { foreground: 'focus', background, kind: 'non-text' },
    { foreground: 'control-border', background, kind: 'non-text' },
    { foreground: 'accent', background, kind: 'non-text' },
  ]),
  { foreground: 'on-accent', background: 'accent', kind: 'text' },
  // Spec 010: finished and failed jobs are said in words and coloured text,
  // on every surface; the progress bar is a non-text part against its track.
  ...SURFACES.flatMap((background): Pair[] => [
    { foreground: 'done', background, kind: 'text' },
    { foreground: 'failed', background, kind: 'text' },
  ]),
  { foreground: 'progress-bar', background: 'progress-track', kind: 'non-text' },
];
// The close question (S003-N3) is drawn from pairs already declared: text,
// control borders, the accent and the focus mark on surface and
// surface-raised, and on-accent text on the accent.

// Values shared by the four looks. Sizes are in rem so they follow the
// system's text size and display scaling (S002-R30).
export const shared: Record<string, string> = {
  'font-body': "'Manrope Variable', system-ui, sans-serif",
  'font-mono': "'IBM Plex Mono', ui-monospace, Consolas, monospace",
  'text-xs': '0.75rem',
  'text-sm': '0.875rem',
  'text-md': '1rem',
  'text-lg': '1.25rem',
  'text-xl': '1.5rem',
  'weight-regular': '500',
  'weight-medium': '600',
  'weight-bold': '700',
  'weight-heavy': '800',
  'line-height': '1.5',
  'space-1': '0.25rem',
  'space-2': '0.5rem',
  'space-3': '0.75rem',
  'space-4': '1rem',
  'space-5': '1.5rem',
  'space-6': '2rem',
  'radius-sm': '0.375rem',
  'radius-md': '0.75rem',
  'radius-lg': '1rem',
  'border-width': '1px',
  'focus-width': '2px',
  'focus-offset': '2px',
  'mark-size': '1.375rem',
  'control-size': '1.125rem',
  'target-size': '2.5rem',
  'sidebar-width': '13rem',
  // With little room (large text in a small window, S002-R30): see base.css.
  'sidebar-width-narrow': '10rem',
  // The space around a screen's content and inside a card.
  'space-page': '2rem',
  'space-card': '1.5rem',
  'space-narrow': '0.75rem',
  'content-max': '40rem',
  // The narrowest an action card gets; cards fill the row beyond it.
  'card-min': '12rem',
  'progress-height': '0.5rem',
  // The tools (spec 018): the tallest a sample is shown, the narrowest a
  // typed value gets, and the corner of a crop area.
  'preview-height': '24rem',
  'field-min': '7rem',
  'handle-size': '1.5rem',
  'full-height': '100vh',
  // The whole of the box that holds an element.
  'full-size': '100%',
  'motion-fast': '150ms',
  'motion-ease': 'cubic-bezier(0.2, 0, 0, 1)',
};
