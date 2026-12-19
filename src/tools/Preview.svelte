<script lang="ts">
  // The sample as it is, with the steps drawn over it (S018-R8 to R11). The
  // system's player shows it when it can; otherwise the core gives still
  // pictures of the moment chosen (R10).
  import { convertFileSrc, invoke } from '@tauri-apps/api/core';
  import { fill, translate, type Language, type TextKey } from '../i18n/index.ts';
  import CropArea from './CropArea.svelte';
  import TimeLine from './TimeLine.svelte';
  import type { ToolState } from './state.svelte.ts';
  import { timeText } from './steps.ts';
  import type { ToolFile } from './types.ts';

  // One sample for the life of the component: the screen makes a new one for
  // another file.
  let { tool, file, language }: { tool: ToolState; file: ToolFile; language: Language } = $props();
  const t = (key: TextKey) => translate(language, key);

  const steps = $derived(tool.steps);
  const source = $derived(convertFileSrc(String(file.id), 'sample'));
  const size = $derived(file.width && file.height ? { width: file.width, height: file.height } : null);
  const timed = $derived(file.kind === 'video' && file.moves);
  const duration = $derived(timed ? file.duration : undefined);
  const frame = $derived(1 / (file.rate ?? 25));
  const from = $derived(steps.trim?.start ?? 0);
  const to = $derived(steps.trim?.end ?? duration ?? Infinity);
  const speed = $derived(steps.speed ?? 1);

  /** The moment shown, in seconds from the first frame. */
  let at = $state(0);
  let playing = $state(false);
  /** The system cannot show this file as it is: stills instead (R10). */
  let stills = $state(false);
  let still = $state.raw<string | null>(null);
  let stillFailed = $state(false);
  let loading = $state(false);
  /** The sound is not heard here, but the result will have it (R9). */
  let unheard = $state(false);
  let video = $state<HTMLVideoElement>();

  /** The player's size must be the one read from the file (R10). */
  function shown(width: number, height: number) {
    if (!size) return;
    if (Math.abs(width - size.width) > 2 || Math.abs(height - size.height) > 2) toStills();
  }

  function toStills() {
    if (stills) return;
    playing = false;
    stills = true;
    void askStill();
  }

  /** One still at a time; while one is made, only the last moment waits. */
  async function askStill() {
    if (loading) return;
    loading = true;
    let made: number | null = null;
    while (made !== at) {
      made = at;
      try {
        still = `data:image/jpeg;base64,${await invoke<string>('tool_still', { tool: tool.id, file: file.id, at: made })}`;
        stillFailed = false;
      } catch (error) {
        stillFailed = still === null;
        console.error('The core gave no still picture.', error);
        break;
      }
    }
    loading = false;
  }

  function seek(seconds: number) {
    at = seconds;
    if (stills) void askStill();
    else if (video) video.currentTime = file.start + seconds;
  }

  // The part shown changed while playing: the loop below follows it.
  function follow() {
    if (!playing || !video) return;
    const now = video.currentTime - file.start;
    if (now >= to || video.ended) {
      stop();
      seek(from);
      return;
    }
    at = Math.max(0, now);
    requestAnimationFrame(follow);
  }

  async function play() {
    if (!video) return;
    if (at < from || at >= to - frame) seek(from);
    try {
      await video.play();
    } catch (error) {
      console.error('The sample could not be played.', error);
      return;
    }
    playing = true;
    requestAnimationFrame(follow);
    setTimeout(listen, 500);
  }

  function stop() {
    playing = false;
    video?.pause();
  }

  /** Only Chromium counts the sound it has decoded; elsewhere nothing is said. */
  function listen() {
    if (!playing || !video || !file.sound) return;
    const heard = (video as { webkitAudioDecodedByteCount?: number }).webkitAudioDecodedByteCount;
    unheard = heard === 0;
    // A slow start is not silence: asked again while nothing was heard.
    if (unheard) setTimeout(listen, 500);
  }

  // The player follows the Speed and Mute steps (R9).
  function settings(element: HTMLVideoElement) {
    $effect(() => {
      element.muted = steps.mute;
      element.preservesPitch = true;
      try {
        // Loading goes back to the default one.
        element.defaultPlaybackRate = speed;
        element.playbackRate = speed;
      } catch {
        // A speed this system cannot play: its own.
        element.playbackRate = 1;
      }
    });
  }
</script>

<div class="preview">
  {#if file.kind === 'audio'}
    <audio controls src={source} aria-label={file.name}></audio>
  {:else}
    <div class="stage">
      <div class="picture" style:--shape={size ? size.width / size.height : undefined}>
        {#if stills}
          {#if still}<img src={still} alt={file.name} aria-busy={loading} />{/if}
        {:else if timed}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            bind:this={video}
            src={source}
            preload="auto"
            playsinline
            aria-label={file.name}
            onloadeddata={(event) => {
              shown(event.currentTarget.videoWidth, event.currentTarget.videoHeight);
              if (!stills) seek(from);
            }}
            onerror={toStills}
            {@attach settings}
          ></video>
        {:else if file.kind === 'video'}
          <!-- One picture with sound: there is no motion to play. -->
          <img src={source} alt={file.name} onerror={toStills} />
        {:else}
          <img
            src={source}
            alt={file.name}
            onload={(event) => {
              const picture = event.currentTarget as HTMLImageElement;
              shown(picture.naturalWidth, picture.naturalHeight);
            }}
            onerror={toStills}
          />
        {/if}
        {#if steps.crop && size && file.moves}
          <CropArea crop={steps.crop} {size} {language} onchange={(crop) => (tool.steps.crop = crop)} />
        {/if}
      </div>
    </div>

    {#if timed}
      <div class="times">
        {#if !stills}
          <button type="button" class="button" onclick={() => (playing ? stop() : play())}>
            {playing ? t('preview.pause') : t('preview.play')}
          </button>
        {/if}
        <span class="moment">
          {timeText(language, at)}{#if duration !== undefined}&nbsp;/&nbsp;{timeText(language, duration)}{/if}
        </span>
      </div>
      {#if duration !== undefined}
        <TimeLine
          {duration}
          {frame}
          {at}
          trim={steps.trim}
          {language}
          onseek={seek}
          ontrim={(trim) => (tool.steps.trim = trim)}
        />
      {/if}
    {/if}
  {/if}

  {#if stills}<p class="say">{t(stillFailed ? 'preview.noStill' : 'preview.stills')}</p>{/if}
  {#if unheard && !steps.mute}<p class="say">{t('preview.unheard')}</p>{/if}
  {#if steps.convert}<p class="say">{t('preview.notTheResult')}</p>{/if}
  {#if steps.crop && file.moves && !size}<p class="say">{fill(language, 'preview.noSize', { name: file.name })}</p>{/if}
</div>

<style>
  .preview {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .stage {
    display: flex;
    justify-content: center;
    padding: var(--space-2);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface-raised);
  }

  /* The box has the picture's own shape, so the crop area is placed by
     shares of it. */
  .picture {
    position: relative;
    width: min(var(--full-size), calc(var(--preview-height) * var(--shape, 1.5)));
    aspect-ratio: var(--shape, auto);
    min-height: var(--target-size);
  }

  .picture > img,
  .picture > video {
    display: block;
    width: var(--full-size);
    height: var(--full-size);
    max-height: var(--preview-height);
    object-fit: contain;
  }

  audio {
    width: var(--full-size);
  }

  .times {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .moment {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }

  .say {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--colour-text-muted);
  }
</style>
