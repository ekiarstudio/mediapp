<script lang="ts">
  // Every batch of this run of the app, wherever it was started: Quick Drop
  // and the tools show this same list (S010-R26, S018-R23).
  import { onMount } from 'svelte';
  import { translate, type Language, type TextKey } from '../i18n/index.ts';
  import BatchSection from './BatchSection.svelte';
  import { expectFocusLoss, first } from './focus.ts';
  import type { QuickDropState } from './state.svelte.ts';

  let { quickDrop, language }: { quickDrop: QuickDropState; language: Language } = $props();
  const t = (key: TextKey) => translate(language, key);
  const chooseButton = first('[data-focus="choose"]');

  // A batch picked before the screen went away is not waited for when it is
  // shown again (R37 against S002-R3).
  onMount(() => () => {
    quickDrop.focusBatch = null;
  });

  // The batch picked last gets the focus once it is on the page (R37).
  $effect(() => {
    const id = quickDrop.focusBatch;
    if (id === null || !quickDrop.batches.some((batch) => batch.id === id)) return;
    document.getElementById(`quick-drop-batch-${id}`)?.focus();
    quickDrop.focusBatch = null;
  });
</script>

{#if quickDrop.batches.length > 0}
  <section class="group" aria-labelledby="quick-drop-batches">
    <div class="batches-head">
      <h2 id="quick-drop-batches">{t('quickDrop.batches')}</h2>
      <button type="button" class="button" onclick={() => quickDrop.cancel('all')}>{t('quickDrop.cancelAll')}</button>
      <button
        type="button"
        class="button"
        data-focus="clear-ended"
        onclick={(event) => {
          expectFocusLoss(event.currentTarget, first('[data-focus="clear-ended"]'), chooseButton);
          quickDrop.clearEnded();
        }}
      >
        {t('quickDrop.clearEnded')}
      </button>
    </div>
    {#each quickDrop.batches as batch (batch.id)}
      <BatchSection {batch} {quickDrop} {language} />
    {/each}
  </section>
{/if}

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  h2 {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  .batches-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .batches-head h2 {
    flex: 1;
    min-width: 0;
  }
</style>
