<script lang="ts">
  // The live region of the app (S010-R36): what it says is replaced, and
  // saying it never moves the keyboard focus. It is two regions, and each
  // announcement goes to the other one, so a text said twice in a row still
  // changes a region and is read again. One sits outside the screens so that
  // it is there whichever screen is shown; each open question carries one
  // inside itself, because a modal dialog makes the page behind it inert.
  // A region starts silent: only what is said after it appears is read.
  import type { Announcement } from '../quickdrop/state.svelte.ts';

  let { announcement }: { announcement: Announcement } = $props();
  // svelte-ignore state_referenced_locally
  const since = announcement.serial;
  const first = $derived(announcement.serial > since && announcement.serial % 2 === 1 ? announcement.text : '');
  const second = $derived(announcement.serial > since && announcement.serial % 2 === 0 ? announcement.text : '');
</script>

<div class="visually-hidden" role="status" aria-live="polite" aria-atomic="true" data-announcer>{first}</div>
<div class="visually-hidden" role="status" aria-live="polite" aria-atomic="true" data-announcer>{second}</div>
