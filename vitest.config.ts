import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { defineConfig } from 'vitest/config';

// The folders left out here are the ones the spec check never scans
// (scripts/check-specs.mjs, SKIPPED_DIRS), so both see the same tests.
const exclude = ['**/node_modules/**', '**/fixtures/**', '**/target/**', '**/dist/**', '**/.git/**'];

// Two projects: interface tests run in a simulated browser with the Svelte
// compiler; every other test runs in plain Node.
export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'node',
          include: ['**/*.test.{ts,mjs}'],
          exclude: [...exclude, 'tests/interface/**'],
        },
      },
      {
        plugins: [svelte(), svelteTesting()],
        test: {
          name: 'interface',
          environment: 'jsdom',
          // The same extensions as the node project, so the two together run
          // every file the spec check counts.
          include: ['tests/interface/**/*.test.{ts,mjs}'],
          exclude,
        },
      },
    ],
  },
});
