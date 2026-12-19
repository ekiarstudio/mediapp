<script lang="ts">
  // The time line of a sample (S018-R8, R12, N3): the moment shown, and with
  // a Trim its start and end. Each is a slider for the mouse and the arrow
  // keys: 0.01 seconds, or 1 second with Shift.
  import { translate, type Language } from '../i18n/index.ts';
  import { hundredths, timeText } from './steps.ts';
  import type { Trim } from './types.ts';

  type Props = {
    duration: number;
    /** The shortest part a Trim may keep: one frame. */
    frame: number;
    at: number;
    trim: Trim | null;
    language: Language;
    onseek: (at: number) => void;
    ontrim: (trim: Trim) => void;
  };
  let { duration, frame, at, trim, language, onseek, ontrim }: Props = $props();

  type Part = 'start' | 'end' | 'at';
  let track = $state<HTMLElement>();
  let held: Part | null = null;

  const end = $derived(trim?.end ?? duration);
  const share = (seconds: number) => `${Math.min(Math.max(seconds / duration, 0), 1) * 100}%`;
  // One frame, in the hundredths that times are kept in.
  const least = $derived(Math.max(0.01, Math.ceil(frame * 100) / 100));

  const parts = $derived<{ part: Part; value: number; min: number; max: number }[]>([
    ...(trim
      ? [
          { part: 'start' as const, value: trim.start, min: 0, max: Math.max(0, end - least) },
          { part: 'end' as const, value: end, min: trim.start + least, max: duration },
        ]
      : []),
    { part: 'at', value: at, min: 0, max: duration },
  ]);

  function set(part: Part, seconds: number) {
    const limits = parts.find((candidate) => candidate.part === part);
    if (!limits) return;
    const value = hundredths(Math.min(Math.max(seconds, limits.min), limits.max));
    if (part === 'at' || !trim) {
      onseek(value);
      return;
    }
    // The end at the end of the file stays "end of the file" (R12).
    if (part === 'start') ontrim({ ...trim, start: value });
    else ontrim({ ...trim, end: value >= hundredths(duration) ? null : value });
    onseek(part === 'end' ? Math.max(0, value - frame) : value);
  }

  function timeAt(event: PointerEvent): number | null {
    const shown = track?.getBoundingClientRect();
    return shown?.width ? ((event.clientX - shown.left) / shown.width) * duration : null;
  }

  function start(event: PointerEvent & { currentTarget: HTMLElement }, part: Part) {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.currentTarget.setPointerCapture?.(event.pointerId);
    held = part;
    if (part !== 'at') return;
    const seconds = timeAt(event);
    if (seconds !== null) set('at', seconds);
  }

  function follow(event: PointerEvent) {
    const seconds = held && timeAt(event);
    if (held && seconds !== null) set(held, seconds as number);
  }

  function keydown(event: KeyboardEvent, part: Part, value: number) {
    const by = event.shiftKey ? 1 : 0.01;
    const to: Record<string, number> = {
      ArrowLeft: value - by,
      ArrowDown: value - by,
      ArrowRight: value + by,
      ArrowUp: value + by,
      Home: 0,
      End: duration,
    };
    if (!(event.key in to)) return;
    event.preventDefault();
    set(part, to[event.key]);
  }
</script>

<div
  class="line"
  bind:this={track}
  role="presentation"
  onpointerdown={(event) => start(event, 'at')}
  onpointermove={follow}
  onpointerup={() => (held = null)}
  onpointercancel={() => (held = null)}
>
  <div class="track"></div>
  {#if trim}
    <div class="part" style:left={share(trim.start)} style:right={share(duration - end)}></div>
  {/if}
  {#each parts as { part, value, min, max } (part)}
    <div
      class={['mark', part]}
      style:left={share(value)}
      role="slider"
      tabindex="0"
      data-time={part}
      aria-label={translate(language, `time.${part}`)}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-valuetext={timeText(language, value)}
      onpointerdown={(event) => start(event, part)}
      onpointermove={follow}
      onpointerup={() => (held = null)}
      onpointercancel={() => (held = null)}
      onkeydown={(event) => keydown(event, part, value)}
    ></div>
  {/each}
</div>

<style>
  .line {
    position: relative;
    height: var(--target-size);
    margin: 0 var(--space-3);
    touch-action: none;
    cursor: pointer;
  }

  .track,
  .part {
    position: absolute;
    top: calc((var(--target-size) - var(--progress-height)) / 2);
    height: var(--progress-height);
    border-radius: var(--radius-sm);
  }

  .track {
    left: 0;
    right: 0;
    background: var(--colour-progress-track);
  }

  .part {
    background: var(--colour-progress-bar);
  }

  .mark {
    position: absolute;
    top: 0;
    width: var(--space-3);
    height: var(--target-size);
    margin-left: calc(var(--space-3) / -2);
    border: var(--focus-width) solid var(--colour-control-border);
    border-radius: var(--radius-sm);
    background: var(--colour-surface-raised);
    touch-action: none;
    cursor: ew-resize;
  }

  .mark.start,
  .mark.end {
    border-color: var(--colour-accent);
    background: var(--colour-accent);
  }

  /* The moment shown is a thin line over the two ends, and under them for
     the mouse where they meet. */
  .mark.at {
    width: var(--space-2);
    margin-left: calc(var(--space-2) / -2);
    background: var(--colour-text);
  }

  .mark.start,
  .mark.end,
  .mark:focus-visible {
    z-index: 1;
  }

  @media (forced-colors: active) {
    .track,
    .part {
      border: var(--border-width) solid CanvasText;
    }

    .part,
    .mark.start,
    .mark.end {
      background: Highlight;
    }
  }
</style>
