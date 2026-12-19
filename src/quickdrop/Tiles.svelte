<script lang="ts">
  // The pinned recipes on Quick Drop (S018-R32 to R34). A tile runs its
  // recipe on the waiting files, or on the files dropped on it, which the
  // core finds by its `data-tile`. Its handle moves it, with the mouse or
  // with the arrow keys.
  import { tick } from 'svelte';
  import { fill, plural, translate, type Language } from '../i18n/index.ts';
  import { exampleName, stepsThere } from '../tools/steps.ts';
  import type { RecipesState } from '../tools/state.svelte.ts';
  import type { Recipe } from '../tools/types.ts';
  import type { QuickDropState } from './state.svelte.ts';

  type Props = { recipes: RecipesState; quickDrop: QuickDropState; language: Language };
  let { recipes, quickDrop, language }: Props = $props();

  // The order while a tile is being dragged; null otherwise.
  let dragged = $state.raw<string[] | null>(null);
  let held: string | null = null;
  const tiles = $derived(
    dragged ? dragged.flatMap((id) => recipes.tiles.find((tile) => tile.id === id) ?? []) : recipes.tiles,
  );
  const order = $derived(tiles.map((tile) => tile.id));

  function swapped(ids: string[], id: string, to: number): string[] {
    const rest = ids.filter((other) => other !== id);
    rest.splice(Math.min(Math.max(to, 0), rest.length), 0, id);
    return rest;
  }

  async function move(tile: Recipe, by: number) {
    const at = order.indexOf(tile.id);
    const to = at + by;
    if (to < 0 || to >= order.length) return;
    const done = recipes.order(swapped(order, tile.id, to));
    quickDrop.say(fill(language, 'tile.moved', { name: tile.name, place: to + 1, count: order.length }));
    await tick();
    // Moving an element of the page takes the focus from what is in it.
    document.querySelector<HTMLElement>(`[data-tile="${CSS.escape(tile.id)}"] .handle`)?.focus();
    await done;
  }

  function keydown(event: KeyboardEvent, tile: Recipe) {
    const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    void move(tile, by);
  }

  function start(event: PointerEvent, tile: Recipe) {
    if (event.button !== 0) return;
    event.preventDefault();
    held = tile.id;
    dragged = order;
  }

  // Watched on the window: the handle moves on the page as the order changes.
  function follow(event: PointerEvent) {
    if (held === null || !dragged) return;
    const under = document.elementFromPoint(event.clientX, event.clientY);
    const over = under?.closest<HTMLElement>('[data-tile]')?.dataset.tile;
    if (over && over !== held) dragged = swapped(dragged, held, dragged.indexOf(over));
  }

  function end(keep: boolean) {
    if (held === null || !dragged) return;
    const ids = dragged;
    held = null;
    dragged = null;
    if (keep && ids.join() !== recipes.tiles.map((tile) => tile.id).join()) void recipes.order(ids);
  }
</script>

<svelte:window onpointermove={follow} onpointerup={() => end(true)} onpointercancel={() => end(false)} />

<section class="tiles-group" aria-labelledby="quick-drop-recipes">
  <h2 id="quick-drop-recipes">{translate(language, 'tile.title')}</h2>
  <ul class="tiles">
    {#each tiles as tile (tile.id)}
      {@const steps = tile.steps!}
      <li class={['tile', quickDrop.overTile === tile.id && 'over']} data-tile={tile.id}>
        <button
          type="button"
          class="run"
          aria-disabled={quickDrop.waiting.reading ? 'true' : undefined}
          onclick={() => quickDrop.runRecipe(tile.id)}
        >
          <span class="tile-name">{tile.name}</span>
          <span class="detail">{plural(language, 'tile.steps', stepsThere(steps).length)}</span>
          <span class="detail example">{exampleName(language, steps, tile.suffix)}</span>
        </button>
        {#if tiles.length > 1}
          <button
            type="button"
            class="handle"
            aria-label={fill(language, 'tile.move', { name: tile.name })}
            title={fill(language, 'tile.move', { name: tile.name })}
            onpointerdown={(event) => start(event, tile)}
            onkeydown={(event) => keydown(event, tile)}
          >
            <span aria-hidden="true">⠿</span>
          </button>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .tiles-group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  h2 {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(var(--card-min), var(--full-size)), 1fr));
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tile {
    display: flex;
    min-width: 0;
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .tile:hover {
    border-color: var(--colour-accent);
  }

  /* Files are over this tile: letting go runs it (S018-R33). */
  .tile.over {
    border-color: var(--colour-accent);
    background: var(--colour-ready);
  }

  .run {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--colour-text);
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  .run[aria-disabled='true'] {
    color: var(--colour-text-muted);
    cursor: not-allowed;
  }

  .tile-name {
    font-weight: var(--weight-bold);
  }

  .detail {
    font-size: var(--text-sm);
    color: var(--colour-text-muted);
    overflow-wrap: anywhere;
  }

  .example {
    font-family: var(--font-mono);
  }

  .handle {
    min-width: var(--target-size);
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--colour-text-muted);
    font: inherit;
    cursor: grab;
    touch-action: none;
  }

  @media (forced-colors: active) {
    .tile {
      border-color: ButtonText;
    }

    .tile.over {
      border-color: Highlight;
    }
  }
</style>
