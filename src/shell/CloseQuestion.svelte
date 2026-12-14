<script lang="ts">
  // The question shown when the window is closed while jobs wait or run
  // (S003-R25). It opens as a modal dialog when it is placed on the page.
  // Escape and the dialog's own cancel both mean keep working, and focus
  // starts on keep working.
  import { onMount } from 'svelte';
  import { closeQuestionText, translate, type Language, type TextKey } from '../i18n/index.ts';
  import type { Announcement } from '../quickdrop/state.svelte.ts';
  import Announcer from './Announcer.svelte';

  type Props = {
    count: number;
    language: Language;
    onanswer: (answer: 'quit' | 'keep') => void;
    onshown: () => void;
    /** What the app says; the page behind this dialog is inert (S010-R36). */
    announcement: Announcement;
  };
  let { count, language, onanswer, onshown, announcement }: Props = $props();
  const t = (key: TextKey) => translate(language, key);

  let dialog = $state<HTMLDialogElement>();
  let keep = $state<HTMLButtonElement>();
  let answered = false;

  onMount(() => {
    dialog?.showModal();
    keep?.focus();
    onshown();
    return () => {
      if (dialog?.open) dialog.close();
    };
  });

  // One answer per question, even when Escape also fires the cancel event.
  function answer(choice: 'quit' | 'keep') {
    if (answered) return;
    answered = true;
    onanswer(choice);
  }

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    answer('keep');
  }

  function cancel(event: Event) {
    event.preventDefault();
    answer('keep');
  }
</script>

<dialog
  bind:this={dialog}
  class="close-question"
  aria-labelledby="close-question-title"
  aria-describedby="close-question-text"
  onkeydown={keydown}
  oncancel={cancel}
>
  <h2 id="close-question-title">{t('closeQuestion.title')}</h2>
  <p id="close-question-text" aria-live="polite">{closeQuestionText(language, count)}</p>
  <div class="answers">
    <button type="button" class="button" onclick={() => answer('quit')}>
      {count === 0 ? t('closeQuestion.quit') : t('closeQuestion.cancelAndQuit')}
    </button>
    <button type="button" class="button main" bind:this={keep} onclick={() => answer('keep')}>
      {t('closeQuestion.keep')}
    </button>
  </div>
  <Announcer {announcement} />
</dialog>

<style>
  .close-question {
    max-width: var(--content-max);
    padding: var(--space-card);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-lg);
    background: var(--colour-surface);
    color: var(--colour-text);
  }

  .close-question::backdrop {
    background: var(--scrim);
  }

  h2 {
    margin: 0 0 var(--space-3);
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  p {
    margin: 0 0 var(--space-5);
  }

  .answers {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  /* Contrast themes (S002-R33): the dialog keeps a real border. */
  @media (forced-colors: active) {
    .close-question {
      border-color: CanvasText;
    }
  }
</style>
