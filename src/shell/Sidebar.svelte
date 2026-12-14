<script lang="ts">
  import { translate, type Language } from '../i18n/index.ts';
  import { GROUPS, type Entry, type EntryId } from './entries.ts';

  type Props = {
    entries: Entry[];
    current: EntryId;
    language: Language;
    codename: string;
    version: string;
    onchoose: (id: EntryId) => void;
  };
  let { entries, current, language, codename, version, onchoose }: Props = $props();

  // Only entries whose feature exists, and only groups that keep one (S002-R2).
  const shown = $derived(
    GROUPS.map((group) => ({ group, entries: entries.filter((e) => e.group === group.id && e.available) })).filter(
      (g) => g.entries.length > 0,
    ),
  );
</script>

<aside class="sidebar">
  <div class="name">
    <span class="mark" aria-hidden="true"></span>
    <span class="text">
      <span class="codename" data-testid="codename">{codename}</span>
      {#if version}
        <span class="version">
          <span class="visually-hidden">{translate(language, 'version.label')}</span>
          <span data-testid="version">{version}</span>
        </span>
      {/if}
    </span>
  </div>
  <nav aria-label={translate(language, 'sidebar.label')}>
    {#each shown as { group, entries: groupEntries } (group.id)}
      <div class={['group', group.id === 'bottom' && 'bottom']}>
        {#if group.label}
          <h2 class="heading">{translate(language, group.label)}</h2>
        {/if}
        <ul>
          {#each groupEntries as entry (entry.id)}
            <li>
              <button
                type="button"
                class="entry"
                data-entry={entry.id}
                aria-current={entry.id === current ? 'page' : undefined}
                onclick={() => onchoose(entry.id)}
              >
                {translate(language, entry.label)}
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </nav>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: var(--sidebar-width);
    min-height: var(--full-size);
    padding: var(--space-4) var(--space-3);
    background: var(--colour-sidebar);
    border-right: var(--border-width) solid var(--colour-divider);
    overflow-y: auto;
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-2) var(--space-3);
  }

  .mark {
    flex: none;
    width: var(--mark-size);
    height: var(--mark-size);
    border-radius: var(--radius-sm);
    background: var(--colour-accent);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .codename {
    font-weight: var(--weight-heavy);
    font-size: var(--text-md);
  }

  .version {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    color: var(--colour-text-muted);
  }

  nav {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
  }

  .bottom {
    margin-top: auto;
  }

  .heading {
    margin: 0;
    padding: var(--space-3) var(--space-3) var(--space-1);
    font-size: var(--text-xs);
    font-weight: var(--weight-heavy);
    text-transform: uppercase;
    color: var(--colour-text-muted);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .entry {
    display: block;
    width: var(--full-size);
    min-height: var(--target-size);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--colour-text-muted);
    font: inherit;
    font-weight: var(--weight-medium);
    text-align: start;
    overflow-wrap: anywhere;
    cursor: pointer;
    transition: background-color var(--motion-fast) var(--motion-ease);
  }

  .entry:hover {
    color: var(--colour-text);
  }

  .entry[aria-current='page'] {
    background: var(--colour-current-entry);
    border-color: var(--colour-control-border);
    color: var(--colour-text);
  }

  /* Contrast themes (S002-R33): the current entry keeps a border in the
     system's highlight colour. Here, not in base.css, so it wins over the
     rule above. */
  @media (forced-colors: active) {
    .entry[aria-current='page'] {
      border-color: Highlight;
    }
  }
</style>
