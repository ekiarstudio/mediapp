// Deletes the source maps from the built interface (dist/ by default), after
// the licence check has read them and before Tauri embeds dist/ in the
// executable (D-034).
//
// Usage: node scripts/remove-source-maps.mjs [dir]

import { existsSync, readdirSync, rmSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { isMain } from './is-main.mjs';

// Removes every file ending in ".map" under dir. Returns their paths relative
// to dir, with "/" separators.
export function removeSourceMaps(dir) {
  if (!existsSync(dir)) throw new Error(`${dir} does not exist; build the interface first.`);
  const removed = [];
  for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith('.map')) continue;
    const path = join(entry.parentPath, entry.name);
    rmSync(path);
    removed.push(relative(dir, path).split(sep).join('/'));
  }
  return removed;
}

if (isMain(import.meta)) {
  const dir = process.argv[2] ?? 'dist';
  try {
    const removed = removeSourceMaps(dir);
    console.log(`Removed ${removed.length} source map(s) from ${dir}.`);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
