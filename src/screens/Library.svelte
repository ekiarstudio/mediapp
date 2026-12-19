<script lang="ts">
  // The Library (S018-R28 to R31): every recipe, with what can be done with
  // it. A recipe the app cannot use is listed with its reason.
  import { onMount, tick } from 'svelte';
  import { en } from '../i18n/en.ts';
  import { fill, translate, type Language, type TextKey } from '../i18n/index.ts';
  import { first, restoreFocus } from '../quickdrop/focus.ts';
  import ConfirmQuestion from '../shell/ConfirmQuestion.svelte';
  import type { RecipesState, ToolsState } from '../tools/state.svelte.ts';
  import { stepsText } from '../tools/steps.ts';
  import type { Recipe } from '../tools/types.ts';

  type Props = {
    recipes: RecipesState;
    tools: ToolsState;
    language: Language;
    /** The recipe's steps are in their tool: show it (R30). */
    onedit: () => void;
  };
  let { recipes, tools, language, onedit }: Props = $props();
  const t = (key: TextKey) => translate(language, key);

  let renaming = $state<string | null>(null);
  let question = $state.raw<{ kind: 'delete' | 'replace'; recipe: Recipe } | null>(null);

  // A recipe copied into the folder by hand is seen here.
  onMount(() => void recipes.load(language));

  const titled = (key: TextKey, recipe: Recipe) => fill(language, key, { name: recipe.name });
  const problem = $derived.by(() => {
    if (recipes.problem === null) return null;
    const key = `recipe.problem.${recipes.problem}` as TextKey;
    return t(key in en ? key : 'recipe.problem.store');
  });

  async function rename(recipe: Recipe, name: string) {
    if (await recipes.rename(recipe.id, name)) await leaveRename(recipe);
  }

  async function leaveRename(recipe: Recipe) {
    renaming = null;
    await tick();
    first(`[data-recipe="${CSS.escape(recipe.id)}"] [data-focus="rename"]`)()?.focus();
  }

  function edit(recipe: Recipe) {
    if (recipe.tool && tools.all[recipe.tool].changed) question = { kind: 'replace', recipe };
    else replace(recipe);
  }

  function replace(recipe: Recipe) {
    if (!recipe.tool) return;
    tools.all[recipe.tool].edit(recipe);
    tools.open = recipe.tool;
    onedit();
  }

  async function confirmed() {
    if (!question) return;
    const { kind, recipe } = question;
    question = null;
    if (kind === 'replace') {
      replace(recipe);
      return;
    }
    if (!(await recipes.remove(recipe.id))) return;
    // A tool that was changing it goes on with its steps, as new ones.
    for (const tool of Object.values(tools.all)) if (tool.editing?.id === recipe.id) tool.editing = null;
    await tick();
    document.getElementById('library-recipes')?.focus();
  }

  function nameField(input: HTMLInputElement) {
    input.focus();
    input.select();
  }
</script>

<section class="library" aria-labelledby="library-title" {@attach restoreFocus}>
  <h1 id="library-title">{t('entry.library')}</h1>

  <section class="group" aria-labelledby="library-recipes">
    <h2 id="library-recipes" tabindex="-1">{t('library.recipes')}</h2>
    {#if problem}<p class="note" role="alert">{problem}</p>{/if}
    {#if recipes.recipes.length === 0 && !problem}
      <p class="muted">{t('library.empty')}</p>
    {/if}
    <ul>
      {#each recipes.recipes as recipe (recipe.id)}
        <li class="recipe" data-recipe={recipe.id}>
          <div class="text">
            {#if renaming === recipe.id}
              <form
                class="row"
                aria-label={titled('recipe.renameNamed', recipe)}
                onsubmit={(event) => {
                  event.preventDefault();
                  void rename(recipe, String(new FormData(event.currentTarget).get('name') ?? ''));
                }}
              >
                <div class="grow">
                  <input
                    name="name"
                    type="text"
                    class="text-field"
                    maxlength="80"
                    autocomplete="off"
                    spellcheck="false"
                    aria-label={t('recipe.name')}
                    value={recipe.name}
                    onkeydown={(event) => {
                      if (event.key !== 'Escape') return;
                      event.preventDefault();
                      void leaveRename(recipe);
                    }}
                    {@attach nameField}
                  />
                </div>
                <button type="submit" class="button main">{t('recipe.save')}</button>
                <button type="button" class="button" onclick={() => leaveRename(recipe)}>
                  {t('quickDrop.nameCancel')}
                </button>
              </form>
            {:else}
              <h3>{recipe.name}</h3>
            {/if}
            {#if recipe.steps}
              <p class="muted">
                {stepsText(language, recipe.steps)}
                {#if recipe.steps.takes}· {t(`kind.${recipe.steps.takes}`)}{/if}
              </p>
              {#if recipe.pinned}<p class="pinned">{t('recipe.pinned')}</p>{/if}
            {:else}
              <p class="problem">{t(`recipe.problem.${recipe.problem ?? 'cannot-read'}`)}</p>
            {/if}
          </div>
          <div class="row">
            {#if recipe.steps}
              {@const steps = recipe.steps}
              <button
                type="button"
                class="button"
                aria-label={titled('recipe.editNamed', recipe)}
                onclick={() => edit(recipe)}
              >
                {t('recipe.edit')}
              </button>
              <button
                type="button"
                class="button"
                data-focus="rename"
                aria-label={titled('recipe.renameNamed', recipe)}
                onclick={() => (renaming = recipe.id)}
              >
                {t('recipe.rename')}
              </button>
              <button
                type="button"
                class="button"
                aria-label={titled('recipe.duplicateNamed', recipe)}
                onclick={() => recipes.add(titled('recipe.copyOf', recipe), steps, false)}
              >
                {t('recipe.duplicate')}
              </button>
              <button
                type="button"
                class="button"
                aria-label={titled(recipe.pinned ? 'recipe.unpinNamed' : 'recipe.pinNamed', recipe)}
                onclick={() => recipes.pin(recipe.id, !recipe.pinned)}
              >
                {t(recipe.pinned ? 'recipe.unpin' : 'recipe.pin')}
              </button>
            {:else}
              <button
                type="button"
                class="button"
                aria-label={titled('quickDrop.showNamed', recipe)}
                onclick={() => recipes.show(recipe.id)}
              >
                {t('quickDrop.show')}
              </button>
            {/if}
            <button
              type="button"
              class="button"
              aria-label={titled('recipe.deleteNamed', recipe)}
              onclick={() => (question = { kind: 'delete', recipe })}
            >
              {t('recipe.delete')}
            </button>
          </div>
        </li>
      {/each}
    </ul>
  </section>
</section>

{#if question}
  <ConfirmQuestion
    title={t(question.kind === 'delete' ? 'recipe.deleteTitle' : 'recipe.replaceTitle')}
    text={question.kind === 'delete'
      ? titled('recipe.deleteText', question.recipe)
      : fill(language, 'recipe.replaceText', { tool: t(`tool.${question.recipe.tool ?? 'convert'}`) })}
    action={t(question.kind === 'delete' ? 'recipe.delete' : 'recipe.replace')}
    cancel={t('quickDrop.nameCancel')}
    onconfirm={confirmed}
    oncancel={() => (question = null)}
  />
{/if}

<style>
  .library,
  .group,
  .text,
  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .library {
    gap: var(--space-5);
  }

  .text {
    flex: 1 1 var(--card-min);
    gap: var(--space-1);
  }

  h1,
  h2,
  h3,
  p,
  ul {
    margin: 0;
  }

  h1 {
    font-size: var(--text-xl);
    font-weight: var(--weight-heavy);
  }

  h2 {
    font-size: var(--text-lg);
    font-weight: var(--weight-bold);
  }

  h3 {
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
    overflow-wrap: anywhere;
  }

  ul {
    padding: 0;
    list-style: none;
  }

  .recipe,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .recipe {
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-divider);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  .grow {
    flex: 1 1 var(--field-min);
  }

  .muted {
    color: var(--colour-text-muted);
  }

  .pinned {
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
  }

  .problem {
    color: var(--colour-failed);
  }

  .note {
    padding: var(--space-3) var(--space-4);
    border: var(--border-width) solid var(--colour-control-border);
    border-radius: var(--radius-md);
    background: var(--colour-surface);
  }

  @media (forced-colors: active) {
    .recipe {
      border-color: CanvasText;
    }
  }
</style>
