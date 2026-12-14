<script lang="ts">
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';
  import { applyLook } from './design/look.ts';
  import { LANGUAGE_TAGS, languageFromSystem } from './i18n/index.ts';
  import Settings from './screens/Settings.svelte';
  import CloseQuestion from './shell/CloseQuestion.svelte';
  import { ENTRIES, OPENING_ENTRY, type EntryId } from './shell/entries.ts';
  import Sidebar from './shell/Sidebar.svelte';
  import { Shell, type KeptChoices } from './shell/state.svelte.ts';

  // The codename is the same in every language, so it needs no translation.
  // It is written here and nowhere else in the interface.
  const CODENAME = 'Mediapp';

  let version = $state('');
  let shell = $state<Shell | null>(null);
  let current = $state<EntryId>(OPENING_ENTRY);
  let sidebar = $state<HTMLElement>();
  // The number of jobs the close question names, or null while it is not
  // open (S003-R25).
  let closeCount = $state<number | null>(null);
  const language = $derived(shell?.language ?? languageFromSystem(navigator.languages));

  type CloseNotice = { open: number } | { count: number };

  // The look and the page language follow the choices in effect, in one
  // step each time they change (S002-R9, R13, R29).
  $effect(() => {
    if (!shell) return;
    applyLook(document.documentElement, shell.colour, shell.theme);
    document.documentElement.lang = LANGUAGE_TAGS[shell.language];
  });

  $effect(() => shell?.followSystem());

  // Two frames, each raced with a short timer in case the engine pauses
  // frames in a window that was never shown (plan 002, start-up step 4).
  const frame = () =>
    new Promise<void>((resolve) => {
      const timer = setTimeout(resolve, 50);
      requestAnimationFrame(() => {
        clearTimeout(timer);
        resolve();
      });
    });

  // The core opens the close question and keeps its number up to date on
  // this channel (S003-R25).
  function watchClose() {
    const channel = new Channel<CloseNotice>((notice) => {
      if ('open' in notice) closeCount = notice.open;
      else if (closeCount !== null) closeCount = notice.count;
    });
    invoke('close_watch', { channel }).catch((error: unknown) => {
      console.error('The core did not accept the close channel.', error);
    });
  }

  // Once the question is on screen, the core is told, so that it does not
  // treat the close as keep working (S003-R26).
  async function closeShown() {
    await frame();
    try {
      await invoke('close_question_shown');
    } catch (error) {
      console.error('The core was not told the close question is shown.', error);
    }
  }

  async function closeAnswer(answer: 'quit' | 'keep') {
    closeCount = null;
    try {
      await invoke('close_answer', { answer });
    } catch (error) {
      console.error('The core did not take the answer to the close question.', error);
    }
  }

  onMount(async () => {
    watchClose();
    try {
      version = await invoke<string>('app_version');
    } catch (error) {
      console.error('The core did not report its version.', error);
    }
    let kept: KeptChoices = {};
    try {
      kept = await invoke<KeptChoices>('shell_state');
    } catch (error) {
      console.error('The core did not report the kept choices; using the first-launch ones.', error);
    }
    shell = new Shell(kept, navigator.languages);
    await tick();
    await frame();
    await frame();
    focusCurrent();
    // Without a version the shell is not told the page is ready: the title
    // would be wrong (S001-R1). The core's safety net shows the window.
    if (!version) return;
    try {
      await invoke('app_ready', { text: `${CODENAME} ${version}` });
    } catch (error) {
      console.error('The shell did not accept the ready signal.', error);
    }
  });

  function focusCurrent() {
    sidebar?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();
  }

  function choose(id: EntryId) {
    current = id;
  }
</script>

{#if shell}
  <div class="frame" bind:this={sidebar}>
    <Sidebar entries={ENTRIES} {current} language={shell.language} codename={CODENAME} {version} onchoose={choose} />
    <main class="content">
      {#if current === 'settings'}
        <Settings {shell} />
      {/if}
    </main>
  </div>
{/if}

{#if closeCount !== null}
  <CloseQuestion count={closeCount} {language} onanswer={closeAnswer} onshown={closeShown} />
{/if}

<style>
  .frame {
    display: flex;
    min-height: var(--full-height);
    /* base.css narrows the layout when large text leaves little room. */
    container: frame / inline-size;
  }

  .content {
    flex: 1;
    min-width: 0;
    padding: var(--space-page);
    overflow-y: auto;
  }
</style>
