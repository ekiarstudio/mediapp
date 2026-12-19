// What the core and the interface say to each other about the tools and the
// recipes (spec 018). The steps have the same form here, in the core and in
// its answers.

export const TOOL_IDS = ['convert', 'trim', 'audio', 'animate'] as const;
export type ToolId = (typeof TOOL_IDS)[number];

export type Kind = 'image' | 'animation' | 'video' | 'audio';

export const SHAPES = ['free', '1:1', '9:16', '16:9', '4:5', '4:3'] as const;
export type Shape = (typeof SHAPES)[number];

export const FORMATS = ['mp4', 'webm', 'mov', 'mkv', 'gif', 'webp', 'png', 'jpg'] as const;
export type Format = (typeof FORMATS)[number];
/** The formats images are joined into (S017-R1). */
export const JOIN_FORMATS: readonly Format[] = ['gif', 'webp', 'mp4'];

export const QUALITIES = ['high', 'normal', 'small'] as const;
export type Quality = (typeof QUALITIES)[number];

/** Seconds from the first frame; no end is the end of the file (S018-R12). */
export type Trim = { start: number; end: number | null };

/**
 * An area by its centre and its size as shares of the picture (S018-R14).
 * For a shape, `width` is the share of the largest area of that shape.
 */
export type Crop = { shape: Shape; x: number; y: number; width: number; height: number };

export type Convert = { format: Format; quality: Quality; rate: number | null; side: number | null };

export type Steps = {
  takes: Kind | null;
  trim: Trim | null;
  crop: Crop | null;
  speed: number | null;
  mute: boolean;
  convert: Convert | null;
  /** Joins images, each shown for these seconds (S018-R20). */
  join: number | null;
};

/** The kinds of step, in the order they always run (S018-R4). */
export const STEP_KINDS = ['trim', 'crop', 'speed', 'mute', 'convert'] as const;
export type StepKind = (typeof STEP_KINDS)[number];

/** One file of a tool, once read (S018-R5). */
export type ToolFile = {
  id: number;
  name: string;
  path: string;
  kind?: Kind;
  problem?: 'cannot-read' | 'not-usable';
  /** The picture as shown: upright, with square pixels. */
  width?: number;
  height?: number;
  /** When the first picture is shown, from the file's start, in seconds. */
  start: number;
  duration?: number;
  rate?: number;
  sound: boolean;
  /** A video whose picture moves: what Trim, Crop, Speed and Mute fit. */
  moves: boolean;
  formats: Format[];
};

export type ToolFiles = {
  tool: ToolId;
  revision: number;
  read: number;
  total: number;
  reading: boolean;
  noFileFound: boolean;
  readingUnavailable?: string;
  files: ToolFile[];
};

export type FileNote = { id: number; reason?: string; endsEarly: boolean };

/** What running the steps would do (S018-R21). */
export type Check = {
  revision: number;
  runs: number;
  files: FileNote[];
  name?: string;
  duration?: number;
  suggestedName?: string;
  unavailable?: string;
};

export type Recipe = {
  id: string;
  name: string;
  steps?: Steps;
  tool?: ToolId;
  suffix?: string;
  pinned: boolean;
  problem?: 'cannot-read' | 'newer' | 'not-steps';
};

/** Every recipe, and the pinned ones in their order. */
export type Listed = { recipes: Recipe[]; pinned: string[] };

/** Where the page found that a drop fell (S018-R6, R33). */
export type DropPlace = 'quickDrop' | { tool: ToolId } | { recipe: string };

export const noFiles = (tool: ToolId): ToolFiles => ({
  tool,
  revision: 0,
  read: 0,
  total: 0,
  reading: false,
  noFileFound: false,
  files: [],
});
