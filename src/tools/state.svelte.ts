// What the page keeps of each tool and of the recipes (spec 018). The core
// owns the files and runs; the steps live here until they are run or saved,
// so a tool is as the user left it when they come back (S018-R7).
import { invoke } from '@tauri-apps/api/core';
import type { Language } from '../i18n/index.ts';
import { refusalCode } from '../quickdrop/state.svelte.ts';
import {
  DEFAULT_SECONDS,
  convertTo,
  fittingKinds,
  hasStep,
  hundredths,
  isAnimation,
  offeredFormats,
  ownSteps,
  takesOf,
  usable,
  usualFormat,
  wholePicture,
} from './steps.ts';
import {
  JOIN_FORMATS,
  TOOL_IDS,
  noFiles,
  type Check,
  type Format,
  type Kind,
  type Listed,
  type Recipe,
  type StepKind,
  type Steps,
  type ToolFile,
  type ToolFiles,
  type ToolId,
} from './types.ts';

/** How long after the last change the core is asked about it. */
export const CHECK_AFTER_MS = 100;

const copy = (steps: Steps): Steps => JSON.parse(JSON.stringify(steps));

export class ToolState {
  readonly id: ToolId;
  files = $state.raw<ToolFiles>(noFiles('convert'));
  steps = $state<Steps>(ownSteps('convert'));
  /** The sample the user chose; without one it is the first usable file. */
  chosen = $state<number | null>(null);
  readonly usable = $derived(this.files.files.filter(usable));
  readonly sample = $derived<ToolFile | null>(
    this.usable.find((file) => file.id === this.chosen) ?? this.usable[0] ?? null,
  );
  readonly images = $derived(this.usable.filter((file) => file.kind === 'image').length);
  readonly fitting = $derived(fittingKinds(this.files.files));
  readonly formats = $derived(offeredFormats(this.files.files, this.steps.join !== null));
  check = $state.raw<Check | null>(null);
  refusal = $state<string | null>(null);
  /** A setting was brought to the limit of a new sample (S018-R5). */
  limited = $state(false);
  /** The name typed for a join; null while it is the proposed one. */
  name = $state<string | null>(null);
  /** The recipe being edited (S018-R30). */
  editing = $state.raw<{ id: string; name: string } | null>(null);
  #baseline = $state('');
  #fitted: number | null = null;
  #joinRefused = false;
  #starting = false;
  #asked = 0;

  constructor(id: ToolId) {
    this.id = id;
    this.files = noFiles(id);
    this.#settle(ownSteps(id));
  }

  /** True when the user changed the steps since they were set or saved. */
  get changed(): boolean {
    return JSON.stringify(this.steps) !== this.#baseline;
  }

  #settle(steps: Steps): void {
    this.steps = steps;
    this.#baseline = JSON.stringify(this.steps);
  }

  setFiles(files: ToolFiles): void {
    if (files.revision !== this.files.revision) this.refusal = null;
    this.files = files;
    this.#fit();
  }

  choose(file: number): void {
    this.chosen = file;
    this.#fit();
  }

  /** Brings the steps to what a new sample can take (S018-R5). */
  #fit(): void {
    const sample = this.sample;
    this.#offerJoin();
    if (!sample || sample.id === this.#fitted) return;
    this.#fitted = sample.id;
    const untouched = !this.changed && !this.editing;
    let limited = false;
    const { trim, convert } = this.steps;
    const length = sample.duration;
    if (trim && sample.moves && length !== undefined) {
      if (trim.end !== null && trim.end > length + 0.005) {
        trim.end = null;
        limited = true;
      }
      if (trim.start >= length) {
        trim.start = Math.max(0, Math.floor((length - 1 / (sample.rate ?? 25)) * 100) / 100);
        limited = true;
      }
    }
    if (convert && this.steps.join === null) {
      // A recipe being edited keeps its format: it is not for this file.
      if (!this.editing && sample.formats.length > 0 && !sample.formats.includes(convert.format)) {
        this.setFormat(usualFormat(this.id, sample));
        limited = true;
      }
      const side = Math.max(sample.width ?? 0, sample.height ?? 0);
      if (convert.side !== null && side >= 16 && convert.side > side) {
        convert.side = side;
        limited = true;
      }
      if (convert.rate !== null && sample.rate && convert.rate > sample.rate) {
        convert.rate = Math.max(1, hundredths(sample.rate));
        limited = true;
      }
    }
    // What the app chose for itself is not a setting of the user.
    if (untouched) this.#baseline = JSON.stringify(this.steps);
    this.limited = limited && !untouched;
  }

  /** "Join into one file" is on by default with several images (R20). */
  #offerJoin(): void {
    if (this.id !== 'animate' || this.editing || this.usable.length === 0) return;
    const untouched = !this.changed;
    if (this.steps.join !== null && this.images < 2) this.setJoin(false);
    else if (
      this.steps.join === null &&
      !this.#joinRefused &&
      this.images >= 2 &&
      this.sample?.kind === 'image' &&
      this.canJoin
    ) {
      this.setJoin(true);
    } else return;
    this.#joinRefused = false;
    if (untouched) this.#baseline = JSON.stringify(this.steps);
  }

  /** A join takes no other step than its format. */
  get canJoin(): boolean {
    const { trim, crop, speed, mute, convert } = this.steps;
    return convert !== null && !trim && !crop && speed === null && !mute;
  }

  setJoin(on: boolean): void {
    const { convert } = this.steps;
    this.steps.join = on ? DEFAULT_SECONDS : null;
    this.#joinRefused = !on;
    if (!convert) return;
    if (on) {
      convert.rate = null;
      convert.side = null;
      if (!JOIN_FORMATS.includes(convert.format)) convert.format = 'gif';
    } else if (this.sample && !this.sample.formats.includes(convert.format)) {
      this.setFormat(usualFormat(this.id, this.sample));
    }
  }

  /** Another format: a rate and a side are only for an animation (R17). */
  setFormat(format: Format): void {
    const { convert } = this.steps;
    if (!convert) return;
    convert.format = format;
    if (isAnimation(format)) return;
    convert.rate = null;
    convert.side = null;
  }

  /** The kinds of step that can be added now (S018-R3). */
  get addable(): StepKind[] {
    if (this.steps.join !== null) return [];
    return this.fitting.filter((kind) => !hasStep(this.steps, kind));
  }

  add(kind: StepKind): void {
    if (kind === 'trim') this.steps.trim = { start: 0, end: null };
    else if (kind === 'crop') this.steps.crop = wholePicture();
    else if (kind === 'speed') this.steps.speed = 2;
    else if (kind === 'mute') this.steps.mute = true;
    else this.steps.convert = convertTo(this.sample ? usualFormat(this.id, this.sample) : 'mp4');
  }

  remove(kind: StepKind): void {
    if (kind === 'mute') this.steps.mute = false;
    else this.steps[kind] = null;
    if (kind === 'convert') this.steps.join = null;
  }

  /** Puts a recipe's steps in the tool, to change it (S018-R30). */
  edit(recipe: Recipe): void {
    if (!recipe.steps) return;
    this.#settle(copy(recipe.steps));
    this.editing = { id: recipe.id, name: recipe.name };
    this.name = null;
    this.refusal = null;
    this.limited = false;
    // The sample that is there is not a new one: what the recipe keeps is
    // not brought to its limits (R5), or saving it would lose them.
    this.#fitted = this.sample?.id ?? null;
  }

  /** Leaves the recipe as it is and gives the tool its own steps again. */
  stopEditing(): void {
    this.editing = null;
    this.#joinRefused = false;
    this.#settle(ownSteps(this.id));
    this.limited = false;
    this.#fitted = null;
    this.#fit();
  }

  /** What was saved is no longer a change the user could lose. */
  saved(recipe: { id: string; name: string } | null): void {
    this.editing = recipe;
    this.#baseline = JSON.stringify(this.steps);
  }

  /** The steps as a recipe keeps them, with the kind it takes (R26). */
  recipeSteps(wanted: Kind | null): Steps {
    const steps = copy(this.steps);
    return { ...steps, takes: takesOf(steps, wanted) };
  }

  /** The steps as they run here: on every file they fit (R22). */
  #running(): Steps {
    return { ...copy(this.steps), takes: null };
  }

  get empty(): boolean {
    const { trim, crop, speed, mute, convert } = this.steps;
    return !trim && !crop && speed === null && !mute && !convert;
  }

  /** Asks the core what running would do (R21). */
  async ask(): Promise<void> {
    const asked = ++this.#asked;
    if (this.files.files.length === 0 || this.empty) {
      this.check = null;
      return;
    }
    try {
      const check = await invoke<Check>('tool_check', {
        tool: this.id,
        steps: this.#running(),
        sample: this.sample?.id ?? null,
        name: this.name,
      });
      if (asked === this.#asked) this.check = check;
    } catch (error) {
      if (asked !== this.#asked) return;
      this.check = null;
      console.error('The core did not accept the steps.', error);
    }
  }

  /** Runs every step on the files they fit; gives the batch (R22). */
  async run(): Promise<number | null> {
    if (this.#starting) return null;
    this.#starting = true;
    this.refusal = null;
    try {
      return await invoke<number>('tool_run', {
        tool: this.id,
        steps: this.#running(),
        revision: this.files.revision,
        name: this.steps.join === null ? null : (this.name ?? this.check?.suggestedName ?? null),
      });
    } catch (error) {
      this.refusal = refusalCode(error);
      return null;
    } finally {
      this.#starting = false;
    }
  }

  async addFiles(): Promise<void> {
    await this.#call('tool_choose', {});
  }

  async stopReading(): Promise<void> {
    await this.#call('tool_stop_reading', {});
  }

  /** Takes one file out, or every file (R5). */
  async takeOut(file: number | null): Promise<void> {
    await this.#call('tool_remove', { file });
  }

  async #call(command: string, args: Record<string, unknown>): Promise<void> {
    try {
      await invoke(command, { tool: this.id, ...args });
    } catch (error) {
      console.error(`The core did not accept ${command}.`, error);
    }
  }
}

/** The four tools and which of them is open. */
export class ToolsState {
  open = $state<ToolId>('convert');
  readonly all: Record<ToolId, ToolState> = {
    convert: new ToolState('convert'),
    trim: new ToolState('trim'),
    audio: new ToolState('audio'),
    animate: new ToolState('animate'),
  };
  readonly current = $derived(this.all[this.open]);

  setFiles(files: ToolFiles): void {
    if (TOOL_IDS.includes(files.tool)) this.all[files.tool].setFiles(files);
  }
}

/** The recipes of this computer and the pinned ones (S018-R26 to R34). */
export class RecipesState {
  recipes = $state.raw<Recipe[]>([]);
  pinned = $state.raw<string[]>([]);
  /** The code of what could not be done last, for the screen to say. */
  problem = $state<string | null>(null);
  readonly tiles = $derived(
    this.pinned.flatMap((id) => this.recipes.find((recipe) => recipe.id === id && recipe.steps) ?? []),
  );

  #set(listed: Listed): void {
    this.recipes = listed.recipes;
    this.pinned = listed.pinned;
  }

  /** Runs a change of the store; false when it was refused, and said. */
  async #change(command: string, args: Record<string, unknown>): Promise<boolean> {
    try {
      this.#set(await invoke<Listed>(command, args));
      this.problem = null;
      return true;
    } catch (error) {
      console.error(`The core did not accept ${command}.`, error);
      this.problem = refusalCode(error);
      return false;
    }
  }

  /** The examples of the first start are named in this language (R35). */
  load = (language: Language): Promise<boolean> => this.#change('recipes_list', { language });
  rename = (id: string, name: string): Promise<boolean> => this.#change('recipe_change', { id, name, steps: null });
  save = (id: string, steps: Steps): Promise<boolean> => this.#change('recipe_change', { id, name: null, steps });
  pin = (id: string, pin: boolean): Promise<boolean> => this.#change('recipe_pin', { id, pin });
  remove = (id: string): Promise<boolean> => this.#change('recipe_delete', { id });

  async order(ids: string[]): Promise<boolean> {
    // Shown at once; a refusal brings back what is stored.
    const before = this.pinned;
    this.pinned = ids;
    const done = await this.#change('recipes_order', { ids });
    if (!done) this.pinned = before;
    return done;
  }

  /** Keeps a new recipe and gives its id, or null when it was refused. */
  async add(name: string, steps: Steps, pin: boolean): Promise<string | null> {
    try {
      const [id, listed] = await invoke<[string, Listed]>('recipe_add', { name, steps, pin });
      this.#set(listed);
      this.problem = null;
      return id;
    } catch (error) {
      console.error('The core did not keep the recipe.', error);
      this.problem = refusalCode(error);
      return null;
    }
  }

  async show(id: string): Promise<void> {
    try {
      await invoke('recipe_show', { id });
      this.problem = null;
    } catch (error) {
      this.problem = refusalCode(error) === 'gone' ? 'gone' : 'openFailed';
    }
  }
}
