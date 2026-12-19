<script lang="ts">
  // The steps of a tool, always in the order they run (S018-R3, R4), each
  // with its settings (R12 to R17, R20, R37).
  import { tick } from 'svelte';
  import { fill, formatNumber, translate, type Language, type TextKey } from '../i18n/index.ts';
  import ValueField from './ValueField.svelte';
  import { area, cropOf, reshaped, type Area } from './area.ts';
  import type { ToolState } from './state.svelte.ts';
  import {
    LEAST_SPEED,
    MOST_SPEED,
    SPEEDS,
    formatName,
    hasQuality,
    hundredths,
    isAnimation,
    parseNumber,
    parseTime,
    stepText,
    stepsThere,
    timeText,
  } from './steps.ts';
  import { QUALITIES, SHAPES, type Crop, type Format, type StepKind, type Trim } from './types.ts';

  let { tool, language }: { tool: ToolState; language: Language } = $props();
  const t = (key: TextKey) => translate(language, key);

  const steps = $derived(tool.steps);
  const sample = $derived(tool.sample);
  const size = $derived(
    sample?.moves && sample.width && sample.height ? { width: sample.width, height: sample.height } : null,
  );
  const kept = $derived(steps.crop && size ? area(steps.crop, size) : null);
  const formats = $derived(
    steps.convert && !tool.formats.includes(steps.convert.format)
      ? [...tool.formats, steps.convert.format]
      : tool.formats,
  );
  // Only a video made an animation has a rate and a size to choose (R17).
  const animates = $derived(
    !!steps.convert && steps.join === null && isAnimation(steps.convert.format) && (!sample || sample.kind === 'video'),
  );

  const number = (value: number) => String(value).replace('.', language === 'es' ? ',' : '.');
  const whole = (text: string) => {
    const value = parseNumber(text);
    return value === null ? null : Math.round(value);
  };

  /** One frame, in the hundredths that times are kept in. */
  const frame = $derived(sample?.rate ? Math.ceil(100 / sample.rate) / 100 : 0.04);

  function setStart(trim: Trim, value: number | null) {
    if (value === null) return;
    const most = trim.end ?? sample?.duration;
    const last = most === undefined ? value : Math.floor((most - frame) * 100 + 1e-6) / 100;
    tool.steps.trim = { ...trim, start: Math.max(0, Math.min(value, last)) };
  }

  function setEnd(trim: Trim, value: number | null) {
    const past = value !== null && sample?.duration !== undefined && value >= hundredths(sample.duration);
    tool.steps.trim = { ...trim, end: value === null || past ? null : hundredths(Math.max(value, trim.start + frame)) };
  }

  /** One side or the place typed in pixels; a held shape keeps its shape. */
  function setArea(crop: Crop, part: keyof Area, value: number | null) {
    if (value === null || !kept || !size) return;
    const next = { ...kept, [part]: value };
    if (crop.shape !== 'free') {
      const held = kept.width / kept.height;
      if (part === 'width') next.height = value / held;
      if (part === 'height') next.width = value * held;
    }
    // A bigger area keeps its corner while there is room for it.
    next.width = Math.min(next.width, size.width);
    next.height = Math.min(next.height, size.height);
    next.x = Math.min(next.x, size.width - next.width);
    next.y = Math.min(next.y, size.height - next.height);
    tool.steps.crop = cropOf(crop.shape, next, size);
  }

  async function remove(kind: StepKind) {
    tool.remove(kind);
    await tick();
    document.querySelector<HTMLElement>('[data-focus="steps"]')?.focus();
  }

  async function add(kind: StepKind) {
    tool.add(kind);
    await tick();
    document.getElementById(`step-${kind}`)?.focus();
  }

  const AREA: (keyof Area)[] = ['x', 'y', 'width', 'height'];
</script>

<section class="steps" aria-labelledby="tool-steps">
  <h2 id="tool-steps" tabindex="-1" data-focus="steps">{t('tools.steps')}</h2>

  {#if tool.limited}<p class="hint" role="status">{t('tools.limited')}</p>{/if}

  <ol>
    {#each stepsThere(steps) as kind (kind)}
      <li class="step" id={`step-${kind}`} tabindex="-1" data-step={kind} aria-label={stepText(language, steps, kind)}>
        <div class="head">
          <h3>{t(`step.${kind}`)}</h3>
          <button
            type="button"
            class="button"
            aria-label={fill(language, 'tools.removeStep', { step: t(`step.${kind}`) })}
            onclick={() => remove(kind)}
          >
            {t('tools.remove')}
          </button>
        </div>

        {#if kind === 'trim' && steps.trim}
          {@const trim = steps.trim}
          <div class="row">
            <ValueField
              id="trim-start"
              label={t('time.start')}
              {language}
              text={timeText(language, trim.start)}
              parse={parseTime}
              onvalue={(value) => setStart(trim, value)}
            />
            <ValueField
              id="trim-end"
              label={t('time.end')}
              {language}
              text={trim.end === null ? '' : timeText(language, trim.end)}
              parse={parseTime}
              optional
              placeholder={t('time.endOfFile')}
              onvalue={(value) => setEnd(trim, value)}
            />
          </div>
        {:else if kind === 'crop' && steps.crop}
          {@const crop = steps.crop}
          <div class="row" role="group" aria-label={t('crop.shape')}>
            {#each SHAPES as shape (shape)}
              <button
                type="button"
                class="button"
                aria-pressed={crop.shape === shape}
                onclick={() => (tool.steps.crop = reshaped(crop, shape, size))}
              >
                {shape === 'free' ? t('crop.free') : shape}
              </button>
            {/each}
          </div>
          {#if kept && size}
            <div class="row">
              {#each AREA as part (part)}
                <ValueField
                  id={`crop-${part}`}
                  label={t(`crop.${part}`)}
                  {language}
                  text={String(kept[part])}
                  parse={whole}
                  least={part === 'width' || part === 'height' ? 16 : 0}
                  most={part === 'x' || part === 'width' ? size.width : size.height}
                  onvalue={(value) => setArea(crop, part, value)}
                />
              {/each}
            </div>
          {:else if size}
            <p class="hint">{t('tools.reason.crop-too-small')}</p>
          {:else if !sample?.moves}
            <p class="hint">{t('crop.needsVideo')}</p>
          {/if}
        {:else if kind === 'speed' && steps.speed !== null}
          <div class="row" role="group" aria-label={t('step.speed')}>
            {#each SPEEDS as speed (speed)}
              <button
                type="button"
                class="button"
                aria-pressed={steps.speed === speed}
                onclick={() => (tool.steps.speed = speed)}
              >
                {formatNumber(language, speed)}x
              </button>
            {/each}
          </div>
          <ValueField
            id="speed-value"
            label={t('speed.any')}
            {language}
            text={number(steps.speed)}
            parse={parseNumber}
            least={LEAST_SPEED}
            most={MOST_SPEED}
            onvalue={(value) => {
              if (value !== null) tool.steps.speed = hundredths(value);
            }}
          />
        {:else if kind === 'mute'}
          <p class="hint">{t('mute.hint')}</p>
        {:else if kind === 'convert' && steps.convert}
          {@const convert = steps.convert}
          {#if tool.id === 'animate' && (steps.join !== null || (tool.images >= 2 && tool.canJoin))}
            <label class="check">
              <input
                type="checkbox"
                checked={steps.join !== null}
                onchange={(event) => tool.setJoin(event.currentTarget.checked)}
              />
              <span>{t('join.label')}</span>
            </label>
          {/if}
          <div class="field-box">
            <label for="convert-format">{t('convert.format')}</label>
            <select
              id="convert-format"
              class="text-field"
              value={convert.format}
              onchange={(event) => tool.setFormat(event.currentTarget.value as Format)}
            >
              {#each formats as format (format)}
                <option value={format}>{formatName(format)}</option>
              {/each}
            </select>
          </div>
          {#if hasQuality(convert.format)}
            <div class="row" role="group" aria-label={t('convert.quality')}>
              {#each QUALITIES as quality (quality)}
                <button
                  type="button"
                  class="button"
                  aria-pressed={convert.quality === quality}
                  onclick={() => (convert.quality = quality)}
                >
                  {t(`convert.quality.${quality}`)}
                </button>
              {/each}
            </div>
          {/if}
          {#if animates}
            <div class="row">
              <ValueField
                id="convert-rate"
                label={t('convert.rate')}
                {language}
                text={convert.rate === null ? '' : number(convert.rate)}
                parse={parseNumber}
                least={1}
                most={50}
                optional
                placeholder={convert.format === 'gif' ? '15' : '20'}
                onvalue={(value) => (convert.rate = value === null ? null : hundredths(value))}
              />
              <ValueField
                id="convert-side"
                label={t('convert.side')}
                {language}
                text={convert.side === null ? '' : String(convert.side)}
                parse={whole}
                least={16}
                most={16384}
                optional
                placeholder={convert.format === 'gif' ? '640' : '800'}
                onvalue={(value) => (convert.side = value)}
              />
            </div>
          {/if}
          {#if steps.join !== null}
            <ValueField
              id="join-seconds"
              label={t('join.seconds')}
              {language}
              text={number(steps.join)}
              parse={parseNumber}
              least={0.02}
              most={60}
              onvalue={(value) => {
                if (value !== null) tool.steps.join = hundredths(value);
              }}
            />
            <div class="field-box">
              <label for="join-name">{t('quickDrop.nameLabel')}</label>
              <input
                id="join-name"
                type="text"
                class="text-field"
                autocomplete="off"
                spellcheck="false"
                value={tool.name ?? tool.check?.suggestedName ?? ''}
                oninput={(event) => (tool.name = event.currentTarget.value.trim() ? event.currentTarget.value : null)}
              />
            </div>
          {/if}
        {/if}
      </li>
    {/each}
  </ol>

  {#if tool.addable.length > 0}
    <div class="row" role="group" aria-label={t('tools.addStep')}>
      {#each tool.addable as kind (kind)}
        <button type="button" class="button" onclick={() => add(kind)}>
          {fill(language, 'tools.addNamed', { step: t(`step.${kind}`) })}
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .steps,
  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  h2,
  h3 {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  h3 {
    flex: 1;
    min-width: 0;
    font-size: var(--text-md);
  }

  .step {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .head,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .row {
    align-items: flex-start;
  }

  .field-box {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .field-box label {
    font-size: var(--text-sm);
    color: var(--colour-text-muted);
  }

  .check {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target-size);
    font-weight: var(--weight-medium);
  }

  .check input {
    width: var(--control-size);
    height: var(--control-size);
    accent-color: var(--colour-accent);
  }

  .hint {
    margin: 0;
    color: var(--colour-text-muted);
  }

  @media (forced-colors: active) {
    .step {
      border-color: CanvasText;
    }
  }
</style>
