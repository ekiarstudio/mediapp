<script lang="ts">
  import type { ThemeChoice } from '../design/look.ts';
  import type { Colour } from '../design/tokens.ts';
  import { LANGUAGE_NAMES, LANGUAGE_TAGS, translate, type Language, type TextKey } from '../i18n/index.ts';
  import type { Shell } from '../shell/state.svelte.ts';

  let { shell }: { shell: Shell } = $props();
  const t = (key: TextKey) => translate(shell.language, key);

  const THEMES: ThemeChoice[] = ['system', 'light', 'dark'];
  const COLOURS: Colour[] = ['violet', 'orange'];
  const LANGUAGES: Language[] = ['es', 'en'];
</script>

<section class="settings" aria-labelledby="settings-title">
  <h1 id="settings-title">{t('settings.title')}</h1>

  <section class="card" aria-labelledby="appearance-title">
    <h2 id="appearance-title">{t('settings.appearance')}</h2>
    <fieldset>
      <legend>{t('settings.theme')}</legend>
      <div class="options">
        {#each THEMES as choice (choice)}
          <label class="option">
            <input
              type="radio"
              name="theme"
              value={choice}
              checked={shell.themeChoice === choice}
              onchange={() => shell.setThemeChoice(choice)}
            />
            <span>{t(`settings.theme.${choice}`)}</span>
          </label>
        {/each}
      </div>
    </fieldset>
    <fieldset>
      <legend>{t('settings.colour')}</legend>
      <div class="options">
        {#each COLOURS as colour (colour)}
          <label class="option">
            <input
              type="radio"
              name="colour"
              value={colour}
              checked={shell.colour === colour}
              onchange={() => shell.setColour(colour)}
            />
            <span class={['swatch', colour]} aria-hidden="true"></span>
            <span>{t(`settings.colour.${colour}`)}</span>
          </label>
        {/each}
      </div>
    </fieldset>
  </section>

  <section class="card" aria-labelledby="language-title">
    <h2 id="language-title">{t('settings.language')}</h2>
    <fieldset>
      <legend class="visually-hidden">{t('settings.language')}</legend>
      <div class="options">
        {#each LANGUAGES as language (language)}
          <label class="option">
            <input
              type="radio"
              name="language"
              value={language}
              checked={shell.language === language}
              onchange={() => shell.setLanguage(language)}
            />
            <span lang={LANGUAGE_TAGS[language]}>{LANGUAGE_NAMES[language]}</span>
          </label>
        {/each}
      </div>
    </fieldset>
  </section>
</section>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    max-width: var(--content-max);
  }

  h1 {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: var(--weight-heavy);
  }

  h2 {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-card);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-lg);
    background: var(--colour-surface);
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }

  legend {
    padding: 0 0 var(--space-2);
    font-weight: var(--weight-medium);
    color: var(--colour-text-muted);
  }

  .options {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .option {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    max-width: var(--full-size);
    min-height: var(--target-size);
    padding: var(--space-2) var(--space-4);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface-raised);
    cursor: pointer;
  }

  .option:has(input:checked) {
    border-color: var(--colour-accent);
    background: var(--colour-current-entry);
    font-weight: var(--weight-bold);
  }

  input {
    width: var(--control-size);
    height: var(--control-size);
    margin: 0;
    accent-color: var(--colour-accent);
  }

  .swatch {
    width: var(--control-size);
    height: var(--control-size);
    border-radius: var(--radius-sm);
    border: var(--border-width) solid var(--colour-control-border);
  }

  .swatch.violet {
    background: var(--swatch-violet);
  }

  .swatch.orange {
    background: var(--swatch-orange);
  }
</style>
