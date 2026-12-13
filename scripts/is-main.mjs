// True when the module whose import.meta is given was started as the command
// (node scripts/x.mjs), false when it was imported. Uses import.meta.main
// where Node has it, and otherwise compares real paths, so that it works on
// old Node versions (which the tool check must still run on to reject them)
// and through a junction or symlink.

import { realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export function isMain(meta, argv = process.argv) {
  if (typeof meta.main === 'boolean') return meta.main;
  if (!argv[1]) return false;
  try {
    return realpathSync(argv[1]) === realpathSync(fileURLToPath(meta.url));
  } catch {
    return false;
  }
}
