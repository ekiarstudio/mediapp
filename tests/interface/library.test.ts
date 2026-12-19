// The Library and the pinned recipes on Quick Drop (spec 018), with the core
// imitated.
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { en } from '../../src/i18n/en.ts';
import { fill, plural } from '../../src/i18n/index.ts';
import type { Listed } from '../../src/tools/types.ts';
import { mockSystemLanguages, mockSystemMode, stubDialogs, type CoreOptions } from './core.ts';
import { button, eachLanguage, file, files, last, recipe, send, sent, start, steps } from './tools.ts';

beforeEach(() => {
  mockSystemMode(false);
  mockSystemLanguages(['en-US']);
  stubDialogs();
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  // jsdom has none; the tests of drops put their own.
  delete (document as { elementFromPoint?: unknown }).elementFromPoint;
});

const FAST = steps('audio', { mute: true, takes: 'video' });
const listed = (): Listed => ({
  recipes: [
    recipe('1', 'To MP4', { pinned: true }),
    recipe('2', 'Fast', { steps: FAST, tool: 'audio', pinned: true, suffix: 'x2' }),
    recipe('3', 'Loose'),
  ],
  pinned: ['2', '1'],
});
const reordered = (payload: unknown): Listed => ({ ...listed(), pinned: (payload as { ids: string[] }).ids });
const withRecipes = (answers: CoreOptions['answers'] = {}, over: CoreOptions = {}): CoreOptions => ({
  ...over,
  answers: { recipes_list: listed, ...answers },
});
const row = (id: string) => document.querySelector<HTMLElement>(`[data-recipe="${id}"]`)!;
const tiles = () => [...document.querySelectorAll<HTMLElement>('[data-tile]')];
const order = () => tiles().map((tile) => tile.dataset.tile);

test('s018_r28_library_lists_recipes', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, withRecipes());
    await userEvent.setup().click(button(text['entry.library']));
    expect(screen.getByRole('heading', { name: text['library.recipes'] })).toBeTruthy();
    expect(row('2').textContent).toContain('Fast');
    expect(row('2').textContent).toContain(language === 'es' ? 'Velocidad 2x + Silenciar' : 'Speed 2x + Mute');
    expect(row('2').textContent).toContain(text['recipe.pinned']);
    expect(row('3').textContent).not.toContain(text['recipe.pinned']);
  });
});

test('s018_r29_rename_duplicate_pin_delete', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(
      language,
      withRecipes({
        recipe_change: listed,
        recipe_add: () => ['4', listed()],
        recipe_pin: listed,
        recipe_delete: () => ({ recipes: listed().recipes.slice(0, 2), pinned: ['2', '1'] }),
      }),
    );
    const user = userEvent.setup();
    await user.click(button(text['entry.library']));
    const named = (key: 'recipe.renameNamed' | 'recipe.duplicateNamed' | 'recipe.pinNamed' | 'recipe.deleteNamed') =>
      button(fill(language, key, { name: 'Loose' }));

    await user.click(named('recipe.renameNamed'));
    const field = within(row('3')).getByRole('textbox') as HTMLInputElement;
    expect(document.activeElement).toBe(field);
    await user.clear(field);
    await user.type(field, 'New{Enter}');
    expect(last(calls, 'recipe_change')).toEqual({ id: '3', name: 'New', steps: null });
    await waitFor(() => expect(document.activeElement).toBe(named('recipe.renameNamed')));

    await user.click(named('recipe.duplicateNamed'));
    expect(last(calls, 'recipe_add')).toEqual({
      name: fill(language, 'recipe.copyOf', { name: 'Loose' }),
      steps: steps('convert', { takes: 'video' }),
      pin: false,
    });
    await user.click(named('recipe.pinNamed'));
    expect(last(calls, 'recipe_pin')).toEqual({ id: '3', pin: true });

    // Deleting asks first, and the way out has the focus.
    await user.click(named('recipe.deleteNamed'));
    const cancel = within(screen.getByRole('dialog')).getByRole('button', { name: text['quickDrop.nameCancel'] });
    expect(document.activeElement).toBe(cancel);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(sent(calls, 'recipe_delete')).toEqual([]);
    await user.click(named('recipe.deleteNamed'));
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: text['recipe.delete'] }));
    expect(sent(calls, 'recipe_delete')).toEqual([{ id: '3' }]);
    await waitFor(() => expect(document.activeElement?.id).toBe('library-recipes'));
    expect(row('3')).toBeNull();
  });
});

test('s018_r30_edit_asks_before_replacing', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, withRecipes({ recipe_change: listed }));
    const user = userEvent.setup();
    const edit = async () => {
      await user.click(button(text['entry.library']));
      await user.click(button(fill(language, 'recipe.editNamed', { name: 'Fast' })));
    };
    // The tool's own steps, untouched: nothing to lose, so no question.
    await edit();
    expect(screen.getByText(fill(language, 'recipe.editing', { name: 'Fast' }))).toBeTruthy();
    expect(document.querySelector('[data-step="mute"]')).toBeTruthy();
    await user.click(button('4x'));
    await edit();
    const cancel = within(screen.getByRole('dialog')).getByRole('button', { name: text['quickDrop.nameCancel'] });
    await user.click(cancel);
    await user.click(button(text['entry.tools']));
    expect(button('4x').getAttribute('aria-pressed')).toBe('true');
    await user.click(button(text['recipe.save']));
    expect(last(calls, 'recipe_change')).toEqual({ id: '2', name: null, steps: { ...FAST, speed: 4 } });
    // Saved: there is nothing to lose again.
    await edit();
    expect(screen.queryByRole('dialog')).toBeNull();
    await user.click(button(text['recipe.stopEditing']));
    expect(document.querySelector('[data-step="mute"]')).toBeNull();
  });
});

test('s018_r30_deleted_while_edited_keeps_the_steps', async () => {
  await start(
    'en',
    withRecipes(
      { recipe_delete: () => ({ recipes: [], pinned: [] }) },
      { snapshot: { tools: [files('audio', [file(1)])] } },
    ),
  );
  const user = userEvent.setup();
  await user.click(button(en['entry.library']));
  await user.click(button('Edit Fast'));
  await user.click(button(en['entry.library']));
  await user.click(button('Delete Fast'));
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: en['recipe.delete'] }));
  await user.click(button(en['entry.tools']));
  expect(document.querySelector('[data-step="mute"]')).toBeTruthy();
  expect(screen.queryByText(fill('en', 'recipe.editing', { name: 'Fast' }))).toBeNull();
});

test('s018_r30_editing_keeps_the_recipe_whatever_the_sample', async () => {
  const long = steps('trim', { trim: { start: 5, end: 8 }, takes: 'video' });
  const calls = await start('en', {
    snapshot: { tools: [files('trim', [file(1, { duration: 3 })])] },
    answers: {
      recipes_list: () => ({ recipes: [recipe('1', 'Long', { steps: long, tool: 'trim' })], pinned: [] }),
      recipe_change: listed,
    },
  });
  const user = userEvent.setup();
  await user.click(button(en['entry.library']));
  await user.click(button('Edit Long'));
  expect(screen.queryByText(en['tools.limited'])).toBeNull();
  await user.click(button(en['recipe.save']));
  expect(last(calls, 'recipe_change')).toEqual({ id: '1', name: null, steps: long });
});

test('s018_r31_problem_recipes_only_show_and_delete', async () => {
  await eachLanguage(async (language, text) => {
    const PROBLEMS = { a: 'cannot-read', b: 'newer', c: 'not-steps' } as const;
    const bad = Object.entries(PROBLEMS).map(([id, problem]) =>
      recipe(id, `bad${id}`, { steps: undefined, tool: undefined, problem, pinned: true }),
    );
    const calls = await start(language, {
      answers: { recipes_list: () => ({ recipes: bad, pinned: ['a', 'b', 'c'] }) },
    });
    expect(tiles()).toEqual([]);
    const user = userEvent.setup();
    await user.click(button(text['entry.library']));
    for (const [id, problem] of Object.entries(PROBLEMS)) {
      expect(row(id).textContent).toContain(text[`recipe.problem.${problem}`]);
      expect(within(row(id)).getAllByRole('button')).toHaveLength(2);
    }
    await user.click(button(fill(language, 'quickDrop.showNamed', { name: 'badb' })));
    expect(last(calls, 'recipe_show')).toEqual({ id: 'b' });
  });
});

test('s018_r32_tiles_and_their_order', async () => {
  await eachLanguage(async (language) => {
    const calls = await start(language, withRecipes({ recipes_order: reordered }));
    expect(order()).toEqual(['2', '1']);
    const fast = tiles()[0].textContent!;
    expect(fast).toContain('Fast');
    expect(fast).toContain(plural(language, 'tile.steps', 2));
    expect(fast).toContain('clip_x2.mp4');
    const handle = () => button(fill(language, 'tile.move', { name: 'Fast' }));
    handle().focus();
    await userEvent.setup().keyboard('{ArrowRight}');
    expect(last(calls, 'recipes_order')).toEqual({ ids: ['1', '2'] });
    await waitFor(() => expect(order()).toEqual(['1', '2']));
    expect(document.activeElement).toBe(handle());
  });
});

test('s018_r32_order_with_the_mouse', async () => {
  const calls = await start('en', withRecipes({ recipes_order: reordered }));
  document.elementFromPoint = () => document.querySelector('[data-tile="1"]');
  fireEvent.pointerDown(button('Move Fast: arrow keys or drag'), { button: 0 });
  fireEvent.pointerMove(window, { clientX: 1, clientY: 1 });
  await waitFor(() => expect(order()).toEqual(['1', '2']));
  // Nothing is stored until it is let go.
  expect(sent(calls, 'recipes_order')).toEqual([]);
  fireEvent.pointerUp(window);
  await waitFor(() => expect(sent(calls, 'recipes_order')).toEqual([{ ids: ['1', '2'] }]));
});

test('s018_r33_drop_on_a_tile_runs_at_once', async () => {
  const calls = await start('en', withRecipes());
  vi.stubGlobal('devicePixelRatio', 1.5);
  const seen: number[][] = [];
  document.elementFromPoint = (x: number, y: number) => {
    seen.push([x, y]);
    return document.querySelector('[data-tile="2"] .run');
  };
  send({ drag: 'enter' });
  send({ dragAt: { x: 300, y: 150 } });
  expect(seen).toEqual([[200, 100]]);
  expect(tiles()[0].classList.contains('over')).toBe(true);
  send({ dropped: { number: 8, x: 300, y: 150 } });
  send({ drag: 'drop' });
  await waitFor(() => expect(sent(calls, 'drop_take')).toEqual([{ number: 8, place: { recipe: '2' } }]));
  expect(tiles()[0].classList.contains('over')).toBe(false);
});

test('s018_r33_drop_elsewhere_goes_to_quick_drop', async () => {
  const calls = await start('en', withRecipes());
  send({ drag: 'enter' });
  send({ dropped: { number: 8, x: 1, y: 1 } });
  send({ drag: 'drop' });
  await waitFor(() => expect(sent(calls, 'drop_take')).toEqual([{ number: 8, place: 'quickDrop' }]));
});

test('s018_r34_pick_with_and_without_waiting_files', async () => {
  await eachLanguage(async (language, text) => {
    let code = 'nothing-fits';
    const refuse = () => {
      throw { code };
    };
    const calls = await start(language, withRecipes({ recipe_run: refuse }));
    const user = userEvent.setup();
    const run = () => tiles()[0].querySelector<HTMLElement>('.run')!;
    await user.click(run());
    expect(last(calls, 'recipe_run')).toEqual({ id: '2', revision: 0 });
    expect(screen.getByRole('alert').textContent).toBe(text['tools.reason.nothing-fits']);
    // Once it runs, its batch gets the focus (S010-R37); one that was
    // dropped on a tile does not take it.
    const batch = { action: 'recipe', recipe: 'Fast', ended: 0, total: 0, slots: [], stopped: 'nothing-fits' } as const;
    send({ batchAdded: { ...batch, id: 4, slots: [] } });
    expect(document.activeElement).toBe(run());
    send({ batchAdded: { ...batch, id: 5, slots: [], picked: true } });
    await waitFor(() => expect(document.activeElement?.id).toBe('quick-drop-batch-5'));
    code = 'reading';
    await user.click(run());
    expect(screen.getByRole('alert').textContent).toBe(text['quickDrop.refusal.reading']);
  });
});
