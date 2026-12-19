<script lang="ts">
  // The tools (spec 018): four of them, each with its files, its sample with
  // the steps drawn over it, its steps, and the batches. What a tool holds
  // stays when the user goes to another screen (R7).
  import { tick } from 'svelte';
  import { en } from '../i18n/en.ts';
  import { fill, plural, translate, type Language, type TextKey } from '../i18n/index.ts';
  import BatchList from '../quickdrop/BatchList.svelte';
  import { expectFocusLoss, first, restoreFocus } from '../quickdrop/focus.ts';
  import type { QuickDropState } from '../quickdrop/state.svelte.ts';
  import Preview from '../tools/Preview.svelte';
  import SaveRecipe from '../tools/SaveRecipe.svelte';
  import StepList from '../tools/StepList.svelte';
  import { CHECK_AFTER_MS, type RecipesState, type ToolsState } from '../tools/state.svelte.ts';
  import { reasonText, timeText, usable } from '../tools/steps.ts';
  import { TOOL_IDS, type ToolFile, type ToolId } from '../tools/types.ts';

  type Props = { tools: ToolsState; recipes: RecipesState; quickDrop: QuickDropState; language: Language };
  let { tools, recipes, quickDrop, language }: Props = $props();
  const t = (key: TextKey) => translate(language, key);

  const tool = $derived(tools.current);
  const files = $derived(tool.files);
  const check = $derived(tool.check);
  const notes = $derived(new Map(check?.files.map((note) => [note.id, note])));
  const reason = (code: string) => reasonText(language, code, en);
  const ready = $derived(!!check && check.runs > 0 && !files.reading && !tool.empty);
  let saving = $state(false);
  let saved = $state<string | null>(null);

  // The core is asked a moment after the last change, never while a setting
  // is being dragged (S018-N1).
  $effect(() => {
    void [JSON.stringify(tool.steps), files.files, tool.sample, tool.name];
    const asked = tool;
    const timer = setTimeout(() => void asked.ask(), CHECK_AFTER_MS);
    return () => clearTimeout(timer);
  });

  function open(id: ToolId) {
    tools.open = id;
    saving = false;
    saved = null;
    recipes.problem = null;
  }

  function about(file: ToolFile): string {
    if (file.problem) return reason(file.problem);
    const note = notes.get(file.id);
    if (note?.reason) return fill(language, 'tools.willNotRun', { reason: reason(note.reason) });
    if (note?.endsEarly) return t('tools.willEndEarly');
    return file.kind ? t(`kind.${file.kind}`) : '';
  }

  async function run() {
    if (tool.empty) tool.refusal = 'no-steps';
    else if (files.files.length === 0) tool.refusal = files.reading ? 'reading' : 'no-files';
    else {
      const batch = await tool.run();
      if (batch !== null) quickDrop.focusBatch = batch;
    }
  }

  const refusal = $derived.by(() => {
    const code = tool.refusal;
    if (code === null) return null;
    if (code === 'reading') return t('tools.refusal.reading');
    if (code === 'changed') return t('tools.refusal.changed');
    return reason(code);
  });

  async function leaveSaving(name: string | null) {
    saving = false;
    saved = name;
    if (name !== null) quickDrop.say(fill(language, 'recipe.saved', { name }));
    await tick();
    first('[data-focus="save-as"]')()?.focus();
  }

  async function saveEdited() {
    const { editing } = tool;
    if (!editing) return;
    if (tool.empty) {
      tool.refusal = 'no-steps';
      return;
    }
    if (!(await recipes.save(editing.id, tool.recipeSteps(tool.steps.takes)))) return;
    tool.saved(editing);
    saved = editing.name;
    quickDrop.say(fill(language, 'recipe.saved', { name: editing.name }));
  }

  const choose = first('[data-focus="choose"]');
</script>

<section class="tools" aria-labelledby="tools-title" {@attach restoreFocus}>
  <h1 id="tools-title">{t('entry.tools')}</h1>

  <nav class="row" aria-label={t('tools.choose')}>
    {#each TOOL_IDS as id (id)}
      <button
        type="button"
        class="button"
        data-tool={id}
        aria-current={tools.open === id ? 'true' : undefined}
        onclick={() => open(id)}
      >
        {t(`tool.${id}`)}
      </button>
    {/each}
  </nav>

  {#if tool.editing}
    <div class="note row">
      <p class="grow">{fill(language, 'recipe.editing', { name: tool.editing.name })}</p>
      <button type="button" class="button main" onclick={saveEdited}>{t('recipe.save')}</button>
      <button
        type="button"
        class="button"
        onclick={(event) => {
          expectFocusLoss(event.currentTarget, choose);
          tool.stopEditing();
        }}
      >
        {t('recipe.stopEditing')}
      </button>
    </div>
  {/if}

  <div
    class={['drop', quickDrop.dragging && 'ready']}
    data-drop-area
    data-ready={quickDrop.dragging ? 'true' : undefined}
  >
    <p class="drop-text">{quickDrop.dragging ? t('quickDrop.ready') : t('quickDrop.dropText')}</p>
    <button type="button" class="button main" data-focus="choose" onclick={() => tool.addFiles()}>
      {t('quickDrop.choose')}
    </button>
  </div>

  {#if files.reading}
    <div class="row">
      <p class="grow">{plural(language, 'quickDrop.reading', files.total, { read: files.read })}</p>
      <button
        type="button"
        class="button"
        onclick={(event) => {
          expectFocusLoss(event.currentTarget, choose);
          tool.stopReading();
        }}
      >
        {t('quickDrop.stop')}
      </button>
    </div>
  {/if}
  {#if files.noFileFound}<p class="note">{t('quickDrop.noFileFound')}</p>{/if}
  {#if files.readingUnavailable}
    <p class="note">{fill(language, 'quickDrop.unreadable', { reason: reason(files.readingUnavailable) })}</p>
  {/if}

  <div class="work">
    {#if tool.sample}
      <div class="side">
        <h2>{fill(language, 'tools.sample', { name: tool.sample.name })}</h2>
        {#key `${tool.id} ${tool.sample.id}`}
          <Preview {tool} file={tool.sample} {language} />
        {/key}
      </div>
    {/if}
    <div class="side">
      {#key tool.id}<StepList {tool} {language} />{/key}
    </div>
  </div>

  {#if files.files.length > 0}
    <section class="group" aria-labelledby="tool-files">
      <div class="row">
        <h2 id="tool-files" class="grow">{t('tools.files')}</h2>
        <button
          type="button"
          class="button"
          onclick={(event) => {
            expectFocusLoss(event.currentTarget, choose);
            tool.takeOut(null);
          }}
        >
          {t('quickDrop.clear')}
        </button>
      </div>
      <ul>
        {#each files.files as file (file.id)}
          <li class="file" data-file={file.id}>
            <span class="file-name">{file.name}</span>
            <span class="about">{about(file)}</span>
            {#if usable(file)}
              <button
                type="button"
                class="button"
                aria-pressed={tool.sample?.id === file.id}
                aria-label={fill(language, 'tools.seeNamed', { name: file.name })}
                onclick={() => tool.choose(file.id)}
              >
                {t('tools.see')}
              </button>
            {/if}
            <button
              type="button"
              class="button"
              aria-label={fill(language, 'tools.takeOutNamed', { name: file.name })}
              onclick={(event) => {
                expectFocusLoss(event.currentTarget, first('.file .button'), choose);
                tool.takeOut(file.id);
              }}
            >
              {t('tools.remove')}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <div class="group">
    {#if check?.name && !tool.empty}
      <p class="result" data-result>
        {fill(language, 'quickDrop.result', { name: check.name })}
        {#if check.duration !== undefined}
          · {fill(language, 'tools.duration', { time: timeText(language, check.duration) })}
        {/if}
      </p>
    {/if}
    {#if check?.unavailable}
      <p class="note">{fill(language, 'quickDrop.cardUnavailable', { reason: reason(check.unavailable) })}</p>
    {/if}
    <div class="row">
      <button
        type="button"
        class="button main"
        data-focus="run"
        aria-disabled={ready ? undefined : 'true'}
        onclick={run}
      >
        {check && check.runs > 1 ? plural(language, 'tools.run', check.runs) : t('tools.run')}
      </button>
      <button
        type="button"
        class="button"
        data-focus="save-as"
        aria-disabled={tool.empty ? 'true' : undefined}
        aria-expanded={saving}
        onclick={() => {
          saved = null;
          if (tool.empty) tool.refusal = 'no-steps';
          else saving = true;
        }}
      >
        {t('recipe.saveAs')}
      </button>
    </div>
    {#if refusal}<p class="note" role="alert">{refusal}</p>{/if}
    {#if saving && !tool.empty}
      <SaveRecipe {tool} {recipes} {language} onsaved={leaveSaving} onleave={() => leaveSaving(null)} />
    {/if}
    {#if recipes.problem}
      <p class="note" role="alert">{t(recipes.problem === 'name' ? 'recipe.problem.name' : 'recipe.problem.store')}</p>
    {/if}
    {#if saved !== null}<p class="note">{fill(language, 'recipe.saved', { name: saved })}</p>{/if}
  </div>

  <BatchList {quickDrop} {language} />
</section>

<style>
  .tools,
  .group,
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .tools {
    gap: var(--space-5);
  }

  h1,
  h2 {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: var(--weight-heavy);
  }

  h2 {
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
    overflow-wrap: anywhere;
  }

  p {
    margin: 0;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .grow {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .drop {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--focus-width) dashed var(--colour-control-border);
    border-radius: var(--radius-lg);
  }

  /* Files are over the window: this tool takes them (S018-R6). */
  .drop.ready {
    border-style: solid;
    border-color: var(--colour-accent);
    background: var(--colour-ready);
  }

  .drop-text {
    font-weight: var(--weight-heavy);
  }

  .work {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(calc(2 * var(--card-min)), var(--full-size)), 1fr));
    gap: var(--space-5);
    align-items: start;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .file {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .file-name,
  .result {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .about {
    flex: 1;
    min-width: 0;
    color: var(--colour-text-muted);
  }

  .note {
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .button[aria-disabled='true'] {
    border-color: var(--colour-control-border);
    background: var(--colour-surface-raised);
    color: var(--colour-text-muted);
    cursor: not-allowed;
  }

  @media (forced-colors: active) {
    .drop.ready {
      border-color: Highlight;
    }
  }
</style>
