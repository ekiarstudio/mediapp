<script lang="ts">
  // One batch of Quick Drop (S010-R26 to R32): a heading with how many jobs
  // have ended, Cancel batch, the summary once every job has ended, and the
  // jobs with the actions of their state.
  import { fill, formatPercent, translate, type Language, type TextKey } from '../i18n/index.ts';
  import { expectFocusLoss, first } from './focus.ts';
  import { slotsNeedingFolder } from './names.ts';
  import type { QuickDropState } from './state.svelte.ts';
  import { en } from '../i18n/en.ts';
  import { reasonText } from '../tools/steps.ts';
  import { ENDED_STATES, batchName, type Batch, type Slot } from './types.ts';

  let { batch, quickDrop, language }: { batch: Batch; quickDrop: QuickDropState; language: Language } = $props();
  const t = (key: TextKey) => translate(language, key);

  const action = $derived(batchName(language, batch));
  const total = $derived(batch.slots.length);
  const ended = $derived(batch.slots.filter((slot) => ENDED_STATES.includes(slot.state)).length);
  // The summary belongs to a batch whose jobs have all ended; a retry that
  // is running again hides it until it ends (R32).
  const summary = $derived(total > 0 && ended === total && batch.summary ? batch.summary : null);
  const withFolder = $derived(slotsNeedingFolder(batch.slots));

  /**
   * Cancel and Retry take each other's place: the focus goes to the job's
   * next action, else to the batch, else to the drop button (N4).
   */
  function keepFocus(event: MouseEvent, slot: Slot) {
    expectFocusLoss(
      event.currentTarget,
      first(`#quick-drop-batch-${batch.id} .job[data-slot="${slot.slot}"] .actions button`),
      first(`#quick-drop-batch-${batch.id}`),
      first('[data-focus="choose"]'),
    );
  }

  const named = (key: TextKey, slot: Slot) => fill(language, key, { name: slot.name });
</script>

<section
  id={`quick-drop-batch-${batch.id}`}
  class="batch"
  tabindex="-1"
  aria-labelledby={`quick-drop-batch-title-${batch.id}`}
>
  <div class="head">
    <h3 id={`quick-drop-batch-title-${batch.id}`}>
      {total > 0 ? fill(language, 'quickDrop.batch', { action, ended, total }) : action}
    </h3>
    {#if total > 0}
      <button
        type="button"
        class="button"
        aria-label={fill(language, 'quickDrop.cancelBatchNamed', { action })}
        onclick={() => quickDrop.cancel({ batch: batch.id })}
      >
        {t('quickDrop.cancelBatch')}
      </button>
    {/if}
  </div>

  {#if summary}
    <p class="summary">{quickDrop.summaryText(summary)}</p>
  {/if}

  {#if batch.stopped}
    <p class="summary">{reasonText(language, batch.stopped, en)}</p>
  {/if}

  {#if batch.endsEarly?.length}
    <p class="left">{fill(language, 'tools.endsEarly', { names: batch.endsEarly.join(', ') })}</p>
  {/if}

  {#if batch.notRun?.length}
    <div class="left" data-not-run>
      <p>{t('tools.notRun')}</p>
      <ul>
        {#each batch.notRun as file (file.path)}
          <li><span class="name">{file.name}</span> {reasonText(language, file.reason, en)}</li>
        {/each}
      </ul>
    </div>
  {/if}

  <ul class="jobs">
    {#each batch.slots as slot (slot.slot)}
      {@const active = slot.state === 'waiting' || slot.state === 'running'}
      <li class="job" data-job={slot.job} data-slot={slot.slot} data-state={slot.state}>
        <div class="source">
          <span class="name">{slot.name}</span>
          {#if withFolder.has(slot.slot)}<span class="folder">{slot.folder}</span>{/if}
        </div>

        <div class="status">
          <span class={['state', slot.state]}>{t(`quickDrop.state.${slot.state}`)}</span>
          {#if slot.state === 'running'}
            {#if slot.working || slot.progress === undefined}
              <progress class="bar" aria-label={slot.name}></progress>
              <span class="detail">{t('quickDrop.working')}</span>
            {:else}
              <progress class="bar" aria-label={slot.name} max="100" value={slot.progress}></progress>
              <span class="detail">{formatPercent(language, slot.progress / 100)}</span>
            {/if}
          {/if}
          {#if slot.state === 'failed'}
            <span class="detail">{quickDrop.failureText(slot.failure)}</span>
          {/if}
          {#if slot.state === 'done' && slot.resultName}
            <span class="detail result">{fill(language, 'quickDrop.result', { name: slot.resultName })}</span>
          {/if}
          {#if quickDrop.jobErrors[slot.job]}
            <span class="detail problem">
              {quickDrop.jobErrors[slot.job] === 'notFound' ? t('quickDrop.notFound') : t('quickDrop.openFailed')}
            </span>
          {/if}
        </div>

        <div class="actions">
          {#if active}
            <button
              type="button"
              class="button"
              aria-label={named('quickDrop.cancelNamed', slot)}
              onclick={(event) => {
                keepFocus(event, slot);
                quickDrop.cancel({ job: slot.job });
              }}
            >
              {t('quickDrop.cancel')}
            </button>
          {:else if slot.state === 'done'}
            <button
              type="button"
              class="button"
              aria-label={named('quickDrop.openNamed', slot)}
              onclick={() => quickDrop.open(slot.job)}
            >
              {t('quickDrop.open')}
            </button>
            <button
              type="button"
              class="button"
              aria-label={named('quickDrop.showNamed', slot)}
              onclick={() => quickDrop.show(slot.job)}
            >
              {t('quickDrop.show')}
            </button>
          {:else}
            <button
              type="button"
              class="button"
              aria-label={named('quickDrop.retryNamed', slot)}
              onclick={(event) => {
                keepFocus(event, slot);
                quickDrop.retry(slot.job);
              }}
            >
              {t('quickDrop.retry')}
            </button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
</section>

<style>
  .batch {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-card);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-lg);
    background: var(--colour-surface);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  h3 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
    overflow-wrap: anywhere;
  }

  .summary {
    margin: 0;
    font-weight: var(--weight-medium);
  }

  .left,
  .left p {
    margin: 0;
    color: var(--colour-text-muted);
    overflow-wrap: anywhere;
  }

  .left ul {
    margin: 0;
    padding-inline-start: var(--space-5);
  }

  .jobs {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .job {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface-raised);
  }

  .source {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: min(var(--card-min), var(--full-size));
  }

  .name {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .folder {
    font-size: var(--text-xs);
    color: var(--colour-text-muted);
    overflow-wrap: anywhere;
  }

  .status {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    min-width: min(var(--card-min), var(--full-size));
  }

  .state {
    font-weight: var(--weight-bold);
  }

  .state.done {
    color: var(--colour-done);
  }

  .state.failed {
    color: var(--colour-failed);
  }

  .detail {
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .problem {
    color: var(--colour-failed);
  }

  .bar {
    flex: 1;
    min-width: min(var(--card-min), var(--full-size));
    height: var(--progress-height);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-sm);
    background: var(--colour-progress-track);
    appearance: none;
    overflow: hidden;
    transition: none;
  }

  .bar::-webkit-progress-bar {
    background: var(--colour-progress-track);
  }

  .bar::-webkit-progress-value {
    background: var(--colour-progress-bar);
  }

  .bar::-moz-progress-bar {
    background: var(--colour-progress-bar);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  /* Contrast themes (S002-R33): the bar and the batch keep borders. */
  @media (forced-colors: active) {
    .batch,
    .job {
      border-color: CanvasText;
    }

    .bar::-webkit-progress-value {
      background: Highlight;
    }
  }
</style>
