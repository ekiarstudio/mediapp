<script lang="ts">
  // The crop area over the picture (S018-R8, R13, N3). It moves with the
  // mouse or the arrow keys, and each corner changes its size. Everything is
  // drawn from the steps, with no question to the core.
  import { fill, translate, type Language } from '../i18n/index.ts';
  import { CORNERS, area, moved, resized, type Area, type Corner, type Size } from './area.ts';
  import type { Crop } from './types.ts';

  type Props = { crop: Crop; size: Size; language: Language; onchange: (crop: Crop) => void };
  let { crop, size, language, onchange }: Props = $props();

  const kept = $derived(area(crop, size));
  let box = $state<HTMLElement>();
  // Where a drag began: the pointer, the area then, and what it holds.
  let drag: { x: number; y: number; from: Area; part: Corner | 'all' } | null = null;

  const share = (value: number, of: number) => `${(value / of) * 100}%`;

  function change(part: Corner | 'all', from: Area, dx: number, dy: number) {
    onchange(part === 'all' ? moved(crop.shape, from, size, dx, dy) : resized(crop.shape, from, size, part, dx, dy));
  }

  function start(event: PointerEvent & { currentTarget: HTMLElement }, part: Corner | 'all') {
    if (event.button !== 0 || !kept) return;
    event.stopPropagation();
    event.currentTarget.setPointerCapture?.(event.pointerId);
    drag = { x: event.clientX, y: event.clientY, from: kept, part };
  }

  function follow(event: PointerEvent) {
    const shown = box?.getBoundingClientRect();
    if (!drag || !shown?.width) return;
    const scale = size.width / shown.width;
    change(drag.part, drag.from, (event.clientX - drag.x) * scale, (event.clientY - drag.y) * scale);
  }

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function keydown(event: KeyboardEvent, part: Corner | 'all') {
    const arrow = ARROWS[event.key];
    if (!arrow || !kept) return;
    event.preventDefault();
    // Two pixels is the smallest true move of a video's area.
    const by = event.shiftKey ? 20 : 2;
    change(part, kept, arrow[0] * by, arrow[1] * by);
  }

  const valueText = $derived(kept ? fill(language, 'crop.value', { ...kept }) : '');
</script>

{#if kept}
  <div class="layer" bind:this={box} role="group" aria-label={translate(language, 'crop.area')}>
    <div
      class="kept"
      style:left={share(kept.x, size.width)}
      style:top={share(kept.y, size.height)}
      style:width={share(kept.width, size.width)}
      style:height={share(kept.height, size.height)}
    >
      <div
        class="all"
        role="slider"
        tabindex="0"
        data-crop="all"
        aria-label={translate(language, 'crop.place')}
        aria-valuemin="0"
        aria-valuemax={size.width - kept.width}
        aria-valuenow={kept.x}
        aria-valuetext={valueText}
        onpointerdown={(event) => start(event, 'all')}
        onpointermove={follow}
        onpointerup={() => (drag = null)}
        onpointercancel={() => (drag = null)}
        onkeydown={(event) => keydown(event, 'all')}
      ></div>
      {#each CORNERS as corner (corner)}
        <div
          class={['corner', corner]}
          role="slider"
          tabindex="0"
          data-crop={corner}
          aria-label={translate(language, `crop.corner.${corner}`)}
          aria-valuemin="16"
          aria-valuemax={size.width}
          aria-valuenow={kept.width}
          aria-valuetext={valueText}
          onpointerdown={(event) => start(event, corner)}
          onpointermove={follow}
          onpointerup={() => (drag = null)}
          onpointercancel={() => (drag = null)}
          onkeydown={(event) => keydown(event, corner)}
        ></div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .layer {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .kept {
    position: absolute;
    /* The picture outside the area is dimmed by this one's wide outline. */
    outline: var(--full-height) solid var(--scrim);
    border: var(--focus-width) solid var(--colour-accent);
  }

  .all {
    position: absolute;
    inset: 0;
    cursor: move;
    touch-action: none;
  }

  .corner {
    position: absolute;
    width: var(--handle-size);
    height: var(--handle-size);
    border: var(--focus-width) solid var(--colour-on-accent);
    border-radius: var(--radius-sm);
    background: var(--colour-accent);
    touch-action: none;
  }

  .nw,
  .sw {
    left: 0;
  }

  .ne,
  .se {
    right: 0;
  }

  .nw,
  .ne {
    top: 0;
  }

  .sw,
  .se {
    bottom: 0;
  }

  .nw,
  .se {
    cursor: nwse-resize;
  }

  .ne,
  .sw {
    cursor: nesw-resize;
  }

  .all:focus-visible,
  .corner:focus-visible {
    outline-offset: calc(-1 * var(--focus-width));
  }

  @media (forced-colors: active) {
    .kept,
    .corner {
      border-color: Highlight;
    }
  }
</style>
