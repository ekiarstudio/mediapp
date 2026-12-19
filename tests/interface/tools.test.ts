// The tools' screen of spec 018, with the core imitated.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { en } from '../../src/i18n/en.ts';
import { es } from '../../src/i18n/es.ts';
import { fill, plural } from '../../src/i18n/index.ts';
import type { Batch } from '../../src/quickdrop/types.ts';
import type { Steps, ToolId } from '../../src/tools/types.ts';
import { mockSystemLanguages, mockSystemMode, stubDialogs, type Call } from './core.ts';
import {
  button,
  check,
  crop,
  eachLanguage,
  file,
  files,
  image,
  last,
  send,
  sent,
  start,
  steps,
  time,
} from './tools.ts';

beforeEach(() => {
  mockSystemMode(false);
  mockSystemLanguages(['en-US']);
  stubDialogs();
  // jsdom plays nothing: the moments are set by hand.
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** Opens the Tools screen, on a tool. */
async function openTools(text: typeof en, tool: ToolId) {
  const user = userEvent.setup();
  await user.click(button(text['entry.tools']));
  if (tool !== 'convert') await user.click(button(text[`tool.${tool}`]));
  return user;
}
const stepNames = () => [...document.querySelectorAll<HTMLElement>('[data-step]')].map((li) => li.dataset.step);
const asked = (calls: Call[]) => last(calls, 'tool_check')?.steps as Steps;
const field = (name: string) => screen.getByRole('textbox', { name }) as HTMLInputElement;
const formats = (name: string) => screen.getByRole('combobox', { name }) as HTMLSelectElement;

async function type(name: string, value: string) {
  const user = userEvent.setup();
  await user.clear(field(name));
  await user.type(field(name), `${value}{Enter}`);
  await Promise.resolve();
  flushSync();
}

test('s018_r1_tools_entry_and_four_tools', async () => {
  await eachLanguage(async (language, text) => {
    await start(language);
    await openTools(text, 'convert');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(text['entry.tools']);
    const nav = screen.getByRole('navigation', { name: text['tools.choose'] });
    expect(
      within(nav)
        .getAllByRole('button')
        .map((b) => b.textContent?.trim()),
    ).toEqual([text['tool.convert'], text['tool.trim'], text['tool.audio'], text['tool.animate']]);
  });
});

test('s018_r2_own_steps_already_added', async () => {
  await start('en');
  const user = await openTools(en, 'convert');
  expect(stepNames()).toEqual(['convert']);
  await user.click(button(en['tool.trim']));
  expect(stepNames()).toEqual(['trim', 'crop']);
  await user.click(button(en['tool.audio']));
  expect(stepNames()).toEqual(['speed']);
  await user.click(button(en['tool.animate']));
  expect(stepNames()).toEqual(['convert']);
  expect(formats('Format').value).toBe('gif');
});

test('s018_r3_add_and_remove_steps_that_fit', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, { snapshot: { tools: [files('audio', [file(1)])] } });
    const user = await openTools(text, 'audio');
    const add = (kind: 'trim' | 'mute' | 'crop') => fill(language, 'tools.addNamed', { step: text[`step.${kind}`] });
    await user.click(button(add('mute')));
    await user.click(button(add('trim')));
    // In the order they run, whatever the order they were added in (R4).
    expect(stepNames()).toEqual(['trim', 'speed', 'mute']);
    expect(document.activeElement?.id).toBe('step-trim');
    // Each kind once.
    expect(screen.queryByRole('button', { name: add('mute') })).toBeNull();
    await user.click(button(fill(language, 'tools.removeStep', { step: text['step.speed'] })));
    expect(stepNames()).toEqual(['trim', 'mute']);
    expect(screen.getByRole('button', { name: add('crop') })).toBeTruthy();
    // With images only, the steps of a video are not offered.
    send({ files: files('audio', [image(1)], { revision: 4 }) });
    expect(screen.queryByRole('button', { name: add('crop') })).toBeNull();
  });
});

test('s018_r5_first_usable_by_name_is_the_sample', async () => {
  await eachLanguage(async (language, text) => {
    const list = [file(1, { problem: 'cannot-read', kind: undefined }), file(2), file(3)];
    const calls = await start(language, { snapshot: { tools: [files('convert', list)] } });
    const user = await openTools(text, 'convert');
    const sample = (id: number) => fill(language, 'tools.sample', { name: `clip${id}.mp4` });
    expect(screen.getByRole('heading', { name: sample(2) })).toBeTruthy();
    expect(document.querySelector('[data-file="1"]')!.textContent).toContain(text['tools.reason.cannot-read']);
    await user.click(button(fill(language, 'tools.seeNamed', { name: 'clip3.mp4' })));
    expect(screen.getByRole('heading', { name: sample(3) })).toBeTruthy();
    await user.click(button(fill(language, 'tools.takeOutNamed', { name: 'clip3.mp4' })));
    expect(last(calls, 'tool_remove')).toEqual({ tool: 'convert', file: 3 });
  });
});

test('s018_r5_settings_brought_to_the_limit', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, { snapshot: { tools: [files('trim', [file(1), file(2, { duration: 3 })])] } });
    const user = await openTools(text, 'trim');
    await type(text['time.start'], '5');
    await type(text['time.end'], '8');
    expect(screen.queryByText(text['tools.limited'])).toBeNull();
    await user.click(button(fill(language, 'tools.seeNamed', { name: 'clip2.mp4' })));
    expect(screen.getByText(text['tools.limited'])).toBeTruthy();
    expect(field(text['time.start']).value).toBe(language === 'es' ? '0:02,96' : '0:02.96');
    expect(field(text['time.end']).value).toBe('');
  });
});

test('s018_r6_drop_goes_to_the_tool_on_screen', async () => {
  const calls = await start('en');
  await openTools(en, 'trim');
  send({ drag: 'enter' });
  expect(document.querySelector('[data-drop-area]')!.getAttribute('data-ready')).toBe('true');
  // No other screen covers the tool.
  expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
  send({ dropped: { number: 4, x: 10, y: 10 } });
  send({ drag: 'drop' });
  await waitFor(() => expect(last(calls, 'drop_take')).toEqual({ number: 4, place: { tool: 'trim' } }));
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(en['entry.tools']);
});

test('s018_r7_tool_kept_between_screens', async () => {
  await start('en', { snapshot: { tools: [files('audio', [file(1)])] } });
  const user = await openTools(en, 'audio');
  await user.click(button('4x'));
  await user.click(button(en['entry.quick-drop']));
  await user.click(button(en['entry.tools']));
  expect(button('4x').getAttribute('aria-pressed')).toBe('true');
  expect(screen.getByRole('heading', { name: 'Sample: clip1.mp4' })).toBeTruthy();
});

test('s018_r8_overlay_follows_steps', async () => {
  const calls = await start('en', { snapshot: { tools: [files('trim', [file(1)])] } });
  await openTools(en, 'trim');
  await waitFor(() => expect(sent(calls, 'tool_check')).toHaveLength(1));
  const before = calls.length;
  const kept = crop('all').parentElement!;
  expect(kept.style.width).toBe('100%');
  fireEvent.change(field(en['crop.width']), { target: { value: '960' } });
  flushSync();
  expect(kept.style.width).toBe('50%');
  fireEvent.keyDown(time('start'), { key: 'ArrowRight', shiftKey: true });
  flushSync();
  expect(time('start').style.left).toBe('10%');
  // Drawn with no question to the core in between (N1).
  expect(calls.slice(before)).toEqual([]);
});

test('s018_r8_still_image_has_no_time_line', async () => {
  const sound = file(2, { kind: 'audio', moves: false, width: undefined, height: undefined });
  await start('en', { snapshot: { tools: [files('convert', [image(1)]), files('audio', [sound])] } });
  const user = await openTools(en, 'convert');
  expect(document.querySelector('.picture img')!.getAttribute('src')).toBe('http://sample.localhost/1');
  expect(document.querySelector('[data-time]')).toBeNull();
  await user.click(button(en['tool.audio']));
  expect(document.querySelector('audio')!.getAttribute('src')).toBe('http://sample.localhost/2');
  expect(document.querySelector('.picture')).toBeNull();
});

test('s018_r9_plays_the_part_at_the_speed', async () => {
  const frames: FrameRequestCallback[] = [];
  await start('en', { snapshot: { tools: [files('audio', [file(1, { start: 1.5 })])] } });
  const user = await openTools(en, 'audio');
  await user.click(button('Add: Trim'));
  await user.click(button('Add: Mute'));
  await type(en['time.start'], '2');
  await type(en['time.end'], '4');
  await user.click(button('4x'));
  const video = document.querySelector('video')!;
  expect(video.playbackRate).toBe(4);
  expect(video.muted).toBe(true);
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => frames.push(run));
  await user.click(button(en['preview.play']));
  expect(video.play).toHaveBeenCalled();
  // From the start of the part, counted from the first picture.
  expect(video.currentTime).toBe(3.5);
  video.currentTime = 5.6;
  frames.at(-1)!(0);
  flushSync();
  // At the end of the part it stops and goes back to its start.
  expect(button(en['preview.play'])).toBeTruthy();
  expect(video.currentTime).toBe(3.5);
});

test('s018_r9_says_when_the_sound_is_not_heard', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, { snapshot: { tools: [files('audio', [file(1)])] } });
    const user = await openTools(text, 'audio');
    const video = document.querySelector('video')! as HTMLVideoElement & { webkitAudioDecodedByteCount?: number };
    video.webkitAudioDecodedByteCount = 0;
    await user.click(button(text['preview.play']));
    expect(await screen.findByText(text['preview.unheard'], {}, { timeout: 2000 })).toBeTruthy();
    // It was only slow to start.
    video.webkitAudioDecodedByteCount = 900;
    await waitFor(() => expect(screen.queryByText(text['preview.unheard'])).toBeNull(), { timeout: 2000 });
  });
});

test('s018_r10_error_or_other_size_shows_stills', async () => {
  await eachLanguage(async (language, text) => {
    for (const how of ['error', 'size']) {
      cleanup();
      clearMocks();
      const calls = await start(language, {
        snapshot: { tools: [files('trim', [file(1)])] },
        answers: { tool_still: () => 'AAAA' },
      });
      await openTools(text, 'trim');
      const video = document.querySelector('video')!;
      if (how === 'error') fireEvent.error(video);
      // ProRes loads with no picture size at all.
      else fireEvent.loadedData(video);
      await waitFor(() =>
        expect(document.querySelector('.picture img')?.getAttribute('src')).toBe('data:image/jpeg;base64,AAAA'),
      );
      expect(screen.getByText(text['preview.stills'])).toBeTruthy();
      // Every step can still be set, and the moment asks for its picture.
      expect(crop('all')).toBeTruthy();
      fireEvent.keyDown(time('at'), { key: 'ArrowRight', shiftKey: true });
      await waitFor(() => expect(last(calls, 'tool_still')).toEqual({ tool: 'trim', file: 1, at: 1 }));
    }
  });
});

test('s018_r11_says_what_it_does_not_show', async () => {
  await eachLanguage(async (language, text) => {
    await start(language, { snapshot: { tools: [files('convert', [file(1)]), files('audio', [file(2)])] } });
    const user = await openTools(text, 'convert');
    expect(screen.getByText(text['preview.notTheResult'])).toBeTruthy();
    await user.click(button(text['tool.audio']));
    expect(screen.queryByText(text['preview.notTheResult'])).toBeNull();
  });
});

test('s018_r12_typed_times_in_the_steps', async () => {
  const calls = await start('es', { snapshot: { tools: [files('trim', [file(1)])] } });
  await openTools(es, 'trim');
  await type(es['time.start'], '1,25');
  await type(es['time.end'], '0:02.5');
  await waitFor(() => expect(asked(calls).trim).toEqual({ start: 1.25, end: 2.5 }));
  // The start stays one frame before the end, and an end past the last
  // frame is "end of the file".
  await type(es['time.start'], '9');
  await waitFor(() => expect(asked(calls).trim).toEqual({ start: 2.46, end: 2.5 }));
  await type(es['time.end'], '10');
  await waitFor(() => expect(asked(calls).trim).toEqual({ start: 2.46, end: null }));
  await type(es['time.start'], 'abc');
  expect(screen.getByRole('alert').textContent).toBe(es['tools.wrongValue']);
  expect(field(es['time.start']).value).toBe('0:02,46');
});

test('s018_r13_area_typed_shows_the_rounded_values', async () => {
  await start('en', { snapshot: { tools: [files('trim', [file(1)])] } });
  const user = await openTools(en, 'trim');
  await type(en['crop.width'], '501');
  await type(en['crop.x'], '11');
  expect(Number(field(en['crop.width']).value) % 2).toBe(0);
  expect(Number(field(en['crop.x']).value) % 2).toBe(0);
  await user.click(button('1:1'));
  await type(en['crop.height'], '300');
  expect(field(en['crop.width']).value).toBe('300');
  await type(en['crop.width'], '2');
  expect(field(en['crop.height']).value).toBe('16');
});

test('s018_r15_speed_typed_and_duration_shown', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { tools: [files('audio', [file(1)])] },
      answers: { tool_check: () => check({ name: 'clip1_x3.mp4', duration: 3.33 }) },
    });
    await openTools(text, 'audio');
    await type(text['speed.any'], language === 'es' ? '3,004' : '3.004');
    await waitFor(() => expect(asked(calls).speed).toBe(3));
    await type(text['speed.any'], '50');
    await waitFor(() => expect(asked(calls).speed).toBe(10));
    await waitFor(() => expect(document.querySelector('[data-result]')).toBeTruthy());
    const said = document.querySelector('[data-result]')!.textContent!;
    expect(said).toContain('clip1_x3.mp4');
    expect(said).toContain(language === 'es' ? '0:03,33' : '0:03.33');
  });
});

test('s018_r17_rate_and_side_only_for_a_video_made_an_animation', async () => {
  const calls = await start('en', { snapshot: { tools: [files('animate', [file(1)])] } });
  const user = await openTools(en, 'animate');
  expect(field(en['convert.rate']).placeholder).toBe('15');
  expect(field(en['convert.side']).placeholder).toBe('640');
  await type(en['convert.rate'], '80');
  await type(en['convert.side'], '4');
  await waitFor(() => expect(asked(calls).convert).toMatchObject({ format: 'gif', rate: 50, side: 16 }));
  // GIF has no quality to choose (R37).
  expect(screen.queryByRole('button', { name: en['convert.quality.small'] })).toBeNull();
  await user.selectOptions(formats(en['convert.format']), 'mp4');
  expect(screen.queryByRole('textbox', { name: en['convert.rate'] })).toBeNull();
  await user.click(button(en['convert.quality.small']));
  // What GIF was given does not go along to a format that has none.
  await waitFor(() =>
    expect(asked(calls).convert).toEqual({ format: 'mp4', quality: 'small', rate: null, side: null }),
  );
});

test('s018_r20_join_on_by_default_with_several_images', async () => {
  const calls = await start('en', {
    snapshot: { tools: [files('animate', [image(1), image(2)])] },
    answers: { tool_check: () => check({ suggestedName: 'photo1' }), tool_run: () => 5 },
  });
  const user = await openTools(en, 'animate');
  const join = () => screen.getByRole('checkbox', { name: en['join.label'] }) as HTMLInputElement;
  expect(join().checked).toBe(true);
  await type(en['join.seconds'], '0.07');
  await waitFor(() => expect(field(en['quickDrop.nameLabel']).value).toBe('photo1'));
  await waitFor(() => expect(asked(calls).join).toBe(0.07));
  await waitFor(() => expect(button(en['tools.run']).getAttribute('aria-disabled')).toBeNull());
  await user.click(button(en['tools.run']));
  expect(last(calls, 'tool_run')).toMatchObject({ tool: 'animate', name: 'photo1', revision: 3 });
  await user.click(join());
  // Off stays off, and the images keep the formats of an image.
  expect(formats(en['convert.format']).value).toBe('webp');
  expect(join().checked).toBe(false);
});

test('s018_r21_says_what_will_not_run_and_why', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { tools: [files('trim', [file(1), file(2), file(3)])] },
      answers: {
        tool_check: () =>
          check({
            runs: 2,
            name: 'clip1_cut.mp4',
            files: [
              { id: 2, reason: 'trim-after-end', endsEarly: false },
              { id: 3, endsEarly: true },
            ],
          }),
        tool_run: () => {
          throw { code: 'changed' };
        },
      },
    });
    const user = await openTools(text, 'trim');
    await waitFor(() =>
      expect(document.querySelector('[data-file="2"]')!.textContent).toContain(text['tools.reason.trim-after-end']),
    );
    expect(document.querySelector('[data-file="3"]')!.textContent).toContain(text['tools.willEndEarly']);
    await user.click(button(plural(language, 'tools.run', 2)));
    expect(sent(calls, 'tool_run')).toHaveLength(1);
    expect(screen.getByRole('alert').textContent).toBe(text['tools.refusal.changed']);
  });
});

const BATCH: Batch = {
  id: 9,
  action: 'steps',
  steps: steps('audio', { mute: true }),
  ended: 0,
  total: 1,
  slots: [
    {
      batch: 9,
      slot: 0,
      job: 1,
      source: 'C:\\clips\\clip1.mp4',
      name: 'clip1.mp4',
      folder: 'C:\\clips',
      state: 'waiting',
      working: false,
    },
  ],
  notRun: [{ path: 'C:\\clips\\a.png', name: 'a.png', reason: 'wrong-kind' }],
  endsEarly: ['short.mp4'],
};

test('s018_r22_running_keeps_files_and_steps', async () => {
  const calls = await start('en', {
    snapshot: { tools: [files('audio', [file(1)])] },
    answers: { tool_check: () => check(), tool_run: () => 9 },
  });
  const user = await openTools(en, 'audio');
  await waitFor(() => expect(button(en['tools.run']).getAttribute('aria-disabled')).toBeNull());
  await user.click(button(en['tools.run']));
  expect(last(calls, 'tool_run')).toEqual({ tool: 'audio', steps: steps('audio'), revision: 3, name: null });
  expect(stepNames()).toEqual(['speed']);
  expect(document.querySelector('[data-file="1"]')).toBeTruthy();
  send({ batchAdded: BATCH });
  // The batch gets the focus, as one started from a card does.
  await waitFor(() => expect(document.activeElement?.id).toBe('quick-drop-batch-9'));
});

test('s018_r23_one_list_of_batches', async () => {
  await eachLanguage(async (language, text) => {
    const calls = await start(language, {
      snapshot: { batches: [BATCH] },
      answers: { quick_drop_clear_ended: () => [9] },
    });
    const group = () => document.getElementById('quick-drop-batch-9')?.closest('section');
    const shown = group()!.textContent!;
    expect(shown).toContain(language === 'es' ? 'Velocidad 2x + Silenciar' : 'Speed 2x + Mute');
    expect(shown).toContain(text['tools.reason.wrong-kind']);
    expect(shown).toContain(fill(language, 'tools.endsEarly', { names: 'short.mp4' }));
    const user = await openTools(text, 'trim');
    expect(group()!.textContent).toBe(shown);
    await user.click(button(text['quickDrop.clearEnded']));
    expect(sent(calls, 'quick_drop_clear_ended')).toHaveLength(1);
    await waitFor(() => expect(document.getElementById('quick-drop-batch-9')).toBeNull());
    await user.click(button(text['entry.quick-drop']));
    expect(document.getElementById('quick-drop-batch-9')).toBeNull();
  });
});

test('s018_r26_saved_without_any_file', async () => {
  await eachLanguage(async (language, text) => {
    const mine = { id: '7', name: 'Mine', steps: steps('audio'), tool: 'audio', pinned: true };
    const calls = await start(language, {
      answers: { recipe_add: () => ['7', { recipes: [mine], pinned: ['7'] }] },
    });
    const user = await openTools(text, 'audio');
    await user.click(button(text['recipe.saveAs']));
    const name = field(text['recipe.name']);
    expect(name.value).toBe(language === 'es' ? 'Velocidad 2x' : 'Speed 2x');
    expect(document.activeElement).toBe(name);
    await user.clear(name);
    await user.type(name, 'Mine');
    expect((screen.getByRole('checkbox', { name: text['recipe.pinIt'] }) as HTMLInputElement).checked).toBe(true);
    await user.click(button(text['recipe.save']));
    expect(last(calls, 'recipe_add')).toEqual({ name: 'Mine', steps: steps('audio', { takes: 'video' }), pin: true });
    await waitFor(() =>
      expect(screen.getAllByText(fill(language, 'recipe.saved', { name: 'Mine' })).length).toBeGreaterThan(0),
    );
    await waitFor(() => expect(document.activeElement).toBe(button(text['recipe.saveAs'])));
  });
});

test('s018_n3_everything_with_keys', async () => {
  await start('en', { snapshot: { tools: [files('trim', [file(1)])] } });
  await openTools(en, 'trim');
  const press = (element: HTMLElement, key: string, shiftKey = false) => {
    element.focus();
    expect(document.activeElement).toBe(element);
    fireEvent.keyDown(element, { key, shiftKey });
    flushSync();
  };
  press(crop('se'), 'ArrowLeft', true);
  press(crop('se'), 'ArrowUp', true);
  expect(field(en['crop.width']).value).toBe('1900');
  press(crop('all'), 'ArrowRight');
  expect(crop('all').getAttribute('aria-valuetext')).toContain('2 from the left');
  press(time('start'), 'ArrowRight');
  expect(time('start').getAttribute('aria-valuetext')).toBe('0:00.01');
  press(time('end'), 'ArrowLeft', true);
  expect(time('end').getAttribute('aria-valuetext')).toBe('0:09.00');
  expect(time('end').getAttribute('aria-label')).toBe(en['time.end']);
});
