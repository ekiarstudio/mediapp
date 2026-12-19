<script lang="ts">
  // "Save as recipe" (S018-R26): a name proposed from the steps, the kind of
  // file it takes when there is a choice, and whether to pin it.
  import { onMount } from 'svelte';
  import { translate, type Language, type TextKey } from '../i18n/index.ts';
  import type { RecipesState, ToolState } from './state.svelte.ts';
  import { possibleKinds, stepsText, takesOf } from './steps.ts';
  import type { Kind } from './types.ts';

  type Props = {
    tool: ToolState;
    recipes: RecipesState;
    language: Language;
    onsaved: (name: string) => void;
    onleave: () => void;
  };
  let { tool, recipes, language, onsaved, onleave }: Props = $props();
  const t = (key: TextKey) => translate(language, key);

  const kinds = $derived(possibleKinds(tool.steps));
  // The proposals of the moment the form opens; after that they are the user's.
  // svelte-ignore state_referenced_locally
  let name = $state(stepsText(language, tool.steps));
  // svelte-ignore state_referenced_locally
  let takes = $state<Kind | ''>(takesOf(tool.steps, tool.steps.takes ?? tool.sample?.kind ?? null) ?? '');
  let pin = $state(true);
  let field = $state<HTMLInputElement>();
  let saving = false;

  onMount(() => {
    field?.focus();
    field?.select();
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    saving = true;
    const id = await recipes.add(name, tool.recipeSteps(takes || null), pin);
    saving = false;
    if (id === null) return;
    const kept = recipes.recipes.find((recipe) => recipe.id === id)?.name ?? name;
    // A recipe made while another was edited is the one edited from now on.
    tool.saved(tool.editing ? { id, name: kept } : null);
    onsaved(kept);
  }

  /** Escape in the form leaves it, as Cancel does. */
  function escapeLeaves(form: HTMLElement) {
    const onkeydown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      onleave();
    };
    form.addEventListener('keydown', onkeydown);
    return () => form.removeEventListener('keydown', onkeydown);
  }
</script>

<form class="save" aria-label={t('recipe.saveAs')} onsubmit={save} {@attach escapeLeaves}>
  <label for="recipe-name">{t('recipe.name')}</label>
  <input
    id="recipe-name"
    type="text"
    class="text-field"
    maxlength="80"
    autocomplete="off"
    spellcheck="false"
    bind:this={field}
    bind:value={name}
  />
  {#if kinds.length > 1}
    <label for="recipe-takes">{t('recipe.takes')}</label>
    <select id="recipe-takes" class="text-field" bind:value={takes}>
      {#each kinds as kind (kind)}
        <option value={kind}>{t(`kind.${kind}`)}</option>
      {/each}
      <option value="">{t('kind.any')}</option>
    </select>
  {/if}
  <label class="check">
    <input type="checkbox" bind:checked={pin} />
    <span>{t('recipe.pinIt')}</span>
  </label>
  <div class="answers">
    <button type="submit" class="button main">{t('recipe.save')}</button>
    <button type="button" class="button" onclick={onleave}>{t('quickDrop.nameCancel')}</button>
  </div>
</form>

<style>
  .save {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-accent);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  label {
    font-weight: var(--weight-medium);
  }

  .check,
  .answers {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target-size);
  }

  .check input {
    width: var(--control-size);
    height: var(--control-size);
    accent-color: var(--colour-accent);
  }
</style>
