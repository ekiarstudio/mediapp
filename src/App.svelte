<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';

  // The codename is the same in every language, so it needs no translation.
  const CODENAME = 'Mediapp';

  let version = $state('');
  let heading: HTMLHeadingElement;

  // Ask the core for its version, show it, then tell the shell the text that
  // was actually rendered. The shell puts it in the window title, which is how
  // a test outside the app sees that the page loaded (S001-R1).
  onMount(async () => {
    try {
      version = await invoke<string>('app_version');
    } catch (error) {
      console.error('The core did not report its version.', error);
      return;
    }
    await tick();
    try {
      await invoke('app_ready', { text: heading.textContent });
    } catch (error) {
      console.error('The shell did not accept the ready signal.', error);
    }
  });
</script>

<main>
  <h1 bind:this={heading}>{CODENAME}{version ? ` ${version}` : ''}</h1>
</main>

<style>
  :global(html) {
    color-scheme: light dark;
    font-family: system-ui, sans-serif;
  }

  :global(body) {
    margin: 0;
  }

  main {
    display: grid;
    min-height: 100vh;
    place-items: center;
    margin: 0;
  }

  h1 {
    font-size: 1.5rem;
    font-weight: 600;
  }
</style>
