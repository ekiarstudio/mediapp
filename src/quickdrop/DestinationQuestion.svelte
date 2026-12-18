<script lang="ts">
  // The question of a batch whose results cannot be written (S010-R22 to
  // R25): a modal dialog built like the close question. Focus starts on
  // "Choose a folder…" and goes back, when the question closes, to the
  // control that had it. Escape and the dialog's own cancel decline (R24).
  import { onMount } from 'svelte';
  import { fill, translate, type Language, type TextKey } from '../i18n/index.ts';
  import Announcer from '../shell/Announcer.svelte';
  import type { Announcement } from './state.svelte.ts';
  import type { Question } from './types.ts';

  type Props = {
    question: Question;
    language: Language;
    /** What the app says; the page behind this dialog is inert (S010-R36). */
    announcement: Announcement;
    onchoose: (batch: number) => void;
    ondecline: (batch: number) => void;
  };
  let { question, language, announcement, onchoose, ondecline }: Props = $props();
  const t = (key: TextKey) => translate(language, key);

  let dialog = $state<HTMLDialogElement>();
  let choose = $state<HTMLButtonElement>();
  // The batch whose question was already declined: one answer each, even
  // when Escape also fires the cancel event.
  let declined: number | null = null;

  onMount(() => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialog?.showModal();
    return () => {
      if (dialog?.open) dialog.close();
      before?.focus();
    };
  });

  // Each question, the first and the ones that follow, starts on its choice.
  $effect(() => {
    void question.batch;
    choose?.focus();
  });

  function decline() {
    if (declined === question.batch) return;
    declined = question.batch;
    ondecline(question.batch);
  }

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    decline();
  }

  function cancel(event: Event) {
    event.preventDefault();
    decline();
  }
</script>

<dialog
  bind:this={dialog}
  class="destination-question"
  aria-labelledby="destination-title"
  aria-describedby="destination-text"
  onkeydown={keydown}
  oncancel={cancel}
>
  <h2 id="destination-title">{t('destination.title')}</h2>
  <p id="destination-text">{fill(language, 'destination.text', { folder: question.folder })}</p>
  <div class="answers">
    <button type="button" class="button" onclick={decline}>{t('destination.decline')}</button>
    <button type="button" class="button main" bind:this={choose} onclick={() => onchoose(question.batch)}>
      {t('destination.choose')}
    </button>
  </div>
  <Announcer {announcement} />
</dialog>

<style>
  .destination-question {
    max-width: var(--content-max);
    padding: var(--space-card);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-lg);
    background: var(--colour-surface);
    color: var(--colour-text);
  }

  .destination-question::backdrop {
    background: var(--scrim);
  }

  h2 {
    margin: 0 0 var(--space-3);
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  p {
    margin: 0 0 var(--space-5);
    overflow-wrap: anywhere;
  }

  .answers {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  /* Contrast themes (S002-R33): the dialog keeps a real border. */
  @media (forced-colors: active) {
    .destination-question {
      border-color: CanvasText;
    }
  }
</style>
