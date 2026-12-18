<script lang="ts">
  // The Quick Drop screen (spec 010): the whole of it is the place to drop
  // files; below the drop text come the reading counter, the action cards,
  // the files no card fits, and the batches.
  import { en } from '../i18n/en.ts';
  import { onMount } from 'svelte';
  import { fill, plural, translate, type Language, type TextKey } from '../i18n/index.ts';
  import BatchSection from '../quickdrop/BatchSection.svelte';
  import { expectFocusLoss, first, restoreFocus } from '../quickdrop/focus.ts';
  import type { QuickDropState } from '../quickdrop/state.svelte.ts';
  import type { Card } from '../quickdrop/types.ts';
  import { tick } from 'svelte';

  let { quickDrop, language }: { quickDrop: QuickDropState; language: Language } = $props();
  const t = (key: TextKey) => translate(language, key);

  const waiting = $derived(quickDrop.waiting);
  const unreadable = $derived(waiting.readingUnavailable ? unavailableText(waiting.readingUnavailable) : null);
  // Clear is there whenever there is anything waiting, reading or not (R15).
  const anyWaiting = $derived(
    waiting.total > 0 || waiting.reading || waiting.cards.length > 0 || waiting.withoutCard.length > 0,
  );
  // Cards only come once every file is read, and never beside the reason
  // reading is unavailable (R14, R16).
  const cards = $derived(waiting.reading || unreadable ? [] : waiting.cards);

  function unavailableText(code: string): string {
    const key = `unavailable.${code}` as TextKey;
    return translate(language, key in en ? key : 'unavailable.other');
  }

  const REFUSALS = ['reading', 'changed', 'refused'];
  /** What a refused pick or a click on an unavailable card says (R20, R21). */
  const refusalText = $derived.by(() => {
    const code = quickDrop.refusal;
    if (code === null) return null;
    if (REFUSALS.includes(code)) return t(`quickDrop.refusal.${code}` as TextKey);
    return fill(language, 'quickDrop.cardUnavailable', { reason: unavailableText(code) });
  });

  function cardCount(card: Card): string | null {
    return card.applies < card.usable
      ? fill(language, 'quickDrop.cardCount', { applies: card.applies, usable: card.usable })
      : null;
  }

  // A batch picked before the screen went away is not waited for when it is
  // shown again (R37 against S002-R3).
  onMount(() => () => {
    quickDrop.focusBatch = null;
  });

  const cardOf = (action: string) => first(`[data-action="${action}"]`);

  /** The field shows with its name selected and the focus in it (S017-R2). */
  function nameField(input: HTMLInputElement) {
    input.focus();
    input.select();
    // If the form goes away on its own, the focus returns to the card.
    expectFocusLoss(input, cardOf(quickDrop.naming?.action ?? ''), chooseButton);
  }

  /** Escape in the form leaves it, as Cancel does (S017-R3). */
  const escapeLeaves = (card: Card) => (form: HTMLElement) => {
    const onkeydown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopPropagation();
      leaveNaming(card);
    };
    form.addEventListener('keydown', onkeydown);
    return () => form.removeEventListener('keydown', onkeydown);
  };

  function startNaming(card: Card, name: FormDataEntryValue | null) {
    // The batch that starts takes the focus (R37).
    quickDrop.pick(card, typeof name === 'string' ? name : '');
  }

  /** Cancel keeps the files and the cards and returns to the card (S017-R3). */
  async function leaveNaming(card: Card) {
    quickDrop.cancelNaming();
    await tick();
    cardOf(card.action)()?.focus();
  }

  const chooseButton = first('[data-focus="choose"]');

  // The batch picked last gets the focus once it is on the page (R37).
  $effect(() => {
    const id = quickDrop.focusBatch;
    if (id === null || !quickDrop.batches.some((batch) => batch.id === id)) return;
    document.getElementById(`quick-drop-batch-${id}`)?.focus();
    quickDrop.focusBatch = null;
  });
</script>

<section
  class={['quick-drop', quickDrop.dragging && 'ready']}
  aria-labelledby="quick-drop-title"
  data-drop-area
  {@attach restoreFocus}
  data-ready={quickDrop.dragging ? 'true' : undefined}
>
  <h1 id="quick-drop-title">{t('quickDrop.title')}</h1>

  <div class="drop">
    <p class="drop-text">{quickDrop.dragging ? t('quickDrop.ready') : t('quickDrop.dropText')}</p>
    <p class="hint">{t('quickDrop.dropHint')}</p>
    <button type="button" class="button main" data-focus="choose" onclick={() => quickDrop.choose()}>
      {t('quickDrop.choose')}
    </button>
  </div>

  {#if waiting.reading || anyWaiting}
    <div class="reading">
      {#if waiting.reading}
        <p class="counter">{plural(language, 'quickDrop.reading', waiting.total, { read: waiting.read })}</p>
        <button
          type="button"
          class="button"
          onclick={(event) => {
            expectFocusLoss(event.currentTarget, first('[data-focus="clear-waiting"]'), chooseButton);
            quickDrop.stopReading();
          }}
        >
          {t('quickDrop.stop')}
        </button>
      {/if}
      <button
        type="button"
        class="button"
        data-focus="clear-waiting"
        onclick={(event) => {
          expectFocusLoss(event.currentTarget, chooseButton);
          quickDrop.clearWaiting();
        }}
      >
        {t('quickDrop.clear')}
      </button>
    </div>
  {/if}

  {#if waiting.noFileFound}
    <p class="note">{t('quickDrop.noFileFound')}</p>
  {/if}

  {#if unreadable}
    <p class="note">{fill(language, 'quickDrop.unreadable', { reason: unreadable })}</p>
  {/if}

  {#if cards.length > 0}
    <section class="group" aria-labelledby="quick-drop-actions">
      <h2 id="quick-drop-actions">{t('quickDrop.actions')}</h2>
      <ul class="cards">
        {#each cards as card (card.action)}
          {@const count = cardCount(card)}
          <li>
            <button
              type="button"
              class="card"
              aria-disabled={card.unavailable ? 'true' : undefined}
              aria-describedby={card.unavailable ? `card-reason-${card.action}` : undefined}
              data-action={card.action}
              aria-expanded={quickDrop.naming?.action === card.action ? 'true' : undefined}
              onclick={() => quickDrop.choice(card)}
            >
              <span class="card-name">{quickDrop.actionName(card.action)}</span>
              {#if count}<span class="card-count">{count}</span>{/if}
              {#if card.unavailable}
                <span class="card-count" id={`card-reason-${card.action}`}>
                  {fill(language, 'quickDrop.cardUnavailable', { reason: unavailableText(card.unavailable) })}
                </span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if quickDrop.naming}
    {@const naming = quickDrop.naming}
    <form
      class="naming"
      aria-label={quickDrop.actionName(naming.action)}
      onsubmit={(event) => {
        event.preventDefault();
        startNaming(naming, new FormData(event.currentTarget).get('name'));
      }}
      {@attach escapeLeaves(naming)}
    >
      <label for="quick-drop-name">{t('quickDrop.nameLabel')}</label>
      <div class="naming-row">
        <input
          id="quick-drop-name"
          name="name"
          type="text"
          class="field"
          autocomplete="off"
          spellcheck="false"
          value={naming.suggestedName ?? ''}
          {@attach nameField}
        />
        <button type="submit" class="button main">{t('quickDrop.nameStart')}</button>
        <button type="button" class="button" onclick={() => leaveNaming(naming)}>{t('quickDrop.nameCancel')}</button>
      </div>
    </form>
  {/if}

  {#if refusalText}
    <p class="note" role="alert">{refusalText}</p>
  {/if}

  {#if !waiting.reading && waiting.withoutCard.length > 0}
    <section class="group" aria-labelledby="quick-drop-without">
      <h2 id="quick-drop-without">{t('quickDrop.withoutCard')}</h2>
      <ul class="without">
        {#each waiting.withoutCard as file (file.path)}
          <li>
            <span class="file-name">{file.name}</span>
            <span class="why">{t(`quickDrop.withoutCard.${file.reason}`)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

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
</section>

<style>
  .quick-drop {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-height: calc(var(--full-height) - 2 * var(--space-page));
    padding: var(--space-card);
    border: var(--focus-width) dashed var(--colour-control-border);
    border-radius: var(--radius-lg);
  }

  /* Files are over the window: the place is ready to take them (R3). */
  .quick-drop.ready {
    border-style: solid;
    border-color: var(--colour-accent);
    background: var(--colour-ready);
    transition: background-color var(--motion-fast) var(--motion-ease);
  }

  h1 {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: var(--weight-heavy);
  }

  h2 {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  .drop {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-5) var(--space-4);
    text-align: center;
  }

  .drop-text {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-heavy);
  }

  .hint {
    margin: 0 0 var(--space-3);
    max-width: var(--content-max);
    color: var(--colour-text-muted);
  }

  .reading {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .counter {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-weight: var(--weight-medium);
  }

  .note {
    margin: 0;
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(var(--card-min), var(--full-size)), 1fr));
    gap: var(--space-2);
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    width: var(--full-size);
    min-height: var(--target-size);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
    color: var(--colour-text);
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  .naming {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-accent);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .naming label {
    font-weight: var(--weight-bold);
  }

  .naming-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .field {
    flex: 1 1 min(var(--card-min), var(--full-size));
    min-width: 0;
    min-height: var(--target-size);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface-raised);
    color: var(--colour-text);
    font: inherit;
  }

  .card:hover {
    border-color: var(--colour-accent);
  }

  .card[aria-disabled='true'] {
    background: var(--colour-surface-raised);
    color: var(--colour-text-muted);
    cursor: not-allowed;
  }

  .card-name {
    font-weight: var(--weight-bold);
  }

  .card-count {
    font-size: var(--text-sm);
    color: var(--colour-text-muted);
  }

  .without {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .without li {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .file-name {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .why {
    color: var(--colour-text-muted);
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

  /* Contrast themes (S002-R33): the ready place and the cards keep borders. */
  @media (forced-colors: active) {
    .quick-drop.ready {
      border-color: Highlight;
    }

    .card {
      border-color: ButtonText;
    }
  }
</style>
