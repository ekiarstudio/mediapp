<script lang="ts">
  // A question with one action and a way out: a modal dialog built like the
  // close question. Focus starts on the way out and goes back, when the
  // question closes, to the control that had it. Escape leaves it.
  import { onMount } from 'svelte';

  type Props = {
    title: string;
    text: string;
    action: string;
    cancel: string;
    onconfirm: () => void;
    oncancel: () => void;
  };
  let { title, text, action, cancel, onconfirm, oncancel }: Props = $props();

  let dialog = $state<HTMLDialogElement>();
  let keep = $state<HTMLButtonElement>();
  let answered = false;

  onMount(() => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialog?.showModal();
    keep?.focus();
    return () => {
      if (dialog?.open) dialog.close();
      if (before?.isConnected) before.focus();
    };
  });

  function answer(run: () => void) {
    if (answered) return;
    answered = true;
    run();
  }
</script>

<dialog
  bind:this={dialog}
  class="confirm"
  aria-labelledby="confirm-title"
  aria-describedby="confirm-text"
  onkeydown={(event) => {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    answer(oncancel);
  }}
  oncancel={(event) => {
    event.preventDefault();
    answer(oncancel);
  }}
>
  <h2 id="confirm-title">{title}</h2>
  <p id="confirm-text">{text}</p>
  <div class="answers">
    <button type="button" class="button" onclick={() => answer(onconfirm)}>{action}</button>
    <button type="button" class="button main" bind:this={keep} onclick={() => answer(oncancel)}>{cancel}</button>
  </div>
</dialog>

<style>
  .confirm {
    max-width: var(--content-max);
    padding: var(--space-card);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-lg);
    background: var(--colour-surface);
    color: var(--colour-text);
  }

  .confirm::backdrop {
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

  @media (forced-colors: active) {
    .confirm {
      border-color: CanvasText;
    }
  }
</style>
