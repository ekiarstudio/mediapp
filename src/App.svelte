<script lang="ts">
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { onMount, tick, untrack } from 'svelte';
  import { applyLook } from './design/look.ts';
  import { LANGUAGE_TAGS, languageFromSystem } from './i18n/index.ts';
  import DestinationQuestion from './quickdrop/DestinationQuestion.svelte';
  import { QuickDropState } from './quickdrop/state.svelte.ts';
  import { placeAt } from './quickdrop/place.ts';
  import Library from './screens/Library.svelte';
  import QuickDrop from './screens/QuickDrop.svelte';
  import Settings from './screens/Settings.svelte';
  import Tools from './screens/Tools.svelte';
  import Announcer from './shell/Announcer.svelte';
  import CloseQuestion from './shell/CloseQuestion.svelte';
  import { ENTRIES, OPENING_ENTRY, type EntryId } from './shell/entries.ts';
  import Sidebar from './shell/Sidebar.svelte';
  import { Shell, type KeptChoices } from './shell/state.svelte.ts';
  import { RecipesState, ToolsState } from './tools/state.svelte.ts';

  // The codename is the same in every language, so it needs no translation.
  // It is written here and nowhere else in the interface.
  const CODENAME = 'Mediapp';

  let version = $state('');
  let shell = $state<Shell | null>(null);
  // The screen shown (S010-R1). A drag of files over another screen covers
  // it with Quick Drop without unmounting it (S010-R3), so `marked` is what
  // the sidebar shows as the current entry.
  let current = $state<EntryId>(OPENING_ENTRY);
  let content = $state<HTMLElement>();
  let sidebar = $state<HTMLElement>();
  // The number of jobs the close question names, or null while it is not
  // open (S003-R25).
  let closeCount = $state<number | null>(null);
  const language = $derived(shell?.language ?? languageFromSystem(navigator.languages));

  // The tools and the recipes (spec 018) are kept here, so they outlive
  // their screens (S018-R7).
  const tools = new ToolsState();
  const recipes = new RecipesState();

  // Quick Drop's state: watched from the start, before the window is shown
  // (S010-N3). A question of the app, the close question or the destination
  // question, makes drags and drops be ignored (S010-R5).
  const quickDrop: QuickDropState = new QuickDropState({
    language: () => language,
    blocked: () => closeCount !== null || quickDrop.question !== null,
    ondrop: dropped,
    onfiles: (files) => tools.setFiles(files),
    onScreen: () => current === 'quick-drop',
    // Files go to a tile, to the tool on screen, or to Quick Drop (S018-R6,
    // R33).
    placeAt: (x, y) => placeAt(x, y, current === 'tools' ? { tool: tools.open } : 'quickDrop'),
  });
  const dialogOpen = $derived(closeCount !== null || quickDrop.question !== null);
  const covering = $derived(quickDrop.dragging && current !== 'quick-drop' && current !== 'tools');
  const marked = $derived<EntryId>(covering ? 'quick-drop' : current);

  type CloseNotice = { open: number } | { count: number };

  // The look and the page language follow the choices in effect, in one
  // step each time they change (S002-R9, R13, R29).
  $effect(() => {
    if (!shell) return;
    applyLook(document.documentElement, shell.colour, shell.theme);
    document.documentElement.lang = LANGUAGE_TAGS[shell.language];
  });

  $effect(() => shell?.followSystem());

  // What was said while a question was open is said again when it closes
  // (S010-R36).
  $effect(() => {
    if (!dialogOpen) untrack(() => quickDrop.dialogClosed());
  });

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

  onMount(() => {
    return () => quickDrop.destroy();
  });

  onMount(async () => {
    watchClose();
    // The core's answer holds everything Quick Drop shows, so the first
    // frame is complete (S010-N3, R33).
    const watching = quickDrop.watch();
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
    // The pinned recipes are part of the first frame too (S018-R32).
    await Promise.all([watching, recipes.load(language)]);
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
    // A question that is already open has the focus; the page behind it is inert.
    if (document.querySelector('dialog[open]')) return;
    sidebar?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();
  }

  // Files were dropped: Quick Drop becomes the screen. If the focus was in
  // the screen that goes, it moves to the Quick Drop entry, as choosing the
  // entry would leave it (S002-R3, S010-R3).
  async function dropped() {
    // A tool takes them, and its screen stays (S018-R6).
    if (current === 'tools') return;
    // Only a screen that goes away takes the focus with it: on Quick Drop
    // itself the focus stays where it is.
    const inside = current !== 'quick-drop' && !!content?.contains(document.activeElement);
    current = 'quick-drop';
    if (!inside) return;
    await tick();
    sidebar?.querySelector<HTMLElement>('[data-entry="quick-drop"]')?.focus();
  }

  /** A recipe's steps are in their tool: its screen is shown (S018-R30). */
  async function editing() {
    current = 'tools';
    await tick();
    content?.querySelector<HTMLElement>('[data-tool][aria-current]')?.focus();
  }

  function choose(id: EntryId) {
    current = id;
  }
</script>

{#if shell}
  <div class="frame" bind:this={sidebar}>
    <Sidebar
      entries={ENTRIES}
      current={marked}
      language={shell.language}
      codename={CODENAME}
      {version}
      onchoose={choose}
    />
    <main class="content" bind:this={content}>
      {#if current === 'quick-drop'}
        <QuickDrop {quickDrop} {language} {recipes} />
      {:else if current === 'tools'}
        <Tools {tools} {recipes} {quickDrop} {language} />
      {:else if current === 'library'}
        <Library {recipes} {tools} {language} onedit={editing} />
      {:else if current === 'settings'}
        <Settings {shell} />
      {/if}
      {#if covering}
        <div class="layer"><QuickDrop {quickDrop} {language} {recipes} /></div>
      {/if}
    </main>
  </div>
{/if}

{#if closeCount !== null}
  <CloseQuestion
    count={closeCount}
    {language}
    announcement={quickDrop.announcement}
    onanswer={closeAnswer}
    onshown={closeShown}
  />
{/if}

{#if quickDrop.question}
  <DestinationQuestion
    question={quickDrop.question}
    {language}
    announcement={quickDrop.announcement}
    onchoose={(batch) => quickDrop.destinationChoose(batch)}
    ondecline={(batch) => quickDrop.destinationDecline(batch)}
  />
{/if}

<Announcer announcement={quickDrop.announcement} />

<style>
  .frame {
    display: flex;
    min-height: var(--full-height);
    /* base.css narrows the layout when large text leaves little room. */
    container: frame / inline-size;
  }

  .content {
    position: relative;
    flex: 1;
    min-width: 0;
    padding: var(--space-page);
    overflow-y: auto;
  }

  /* Quick Drop over the screen the user was on, which stays mounted under
     it so the control that has the focus keeps it (S010-R3). */
  .layer {
    position: absolute;
    inset: 0;
    padding: var(--space-page);
    overflow-y: auto;
    background: var(--colour-background);
  }
</style>
