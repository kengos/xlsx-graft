/** Files that `require()` loads as an engine addon and that lack what this package calls. */

import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** The path of a new CommonJS module of the code `source`. */
export function addonFile(source: string): string {
  const path = join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), 'addon.cjs');
  writeFileSync(path, source);
  return path;
}

/** The path of an addon that exports the functions this package calls, but for `name`. */
export function addonWithout(name: string): string {
  return addonFile(`
    const names = ['version', 'checkPolicy', 'verifyPath', 'verifyBytes', 'treePath', 'treeBytes',
      'describeSheetPath', 'describeSheetBytes'];
    const addon = Object.fromEntries(names.map((name) => [name, () => ({ status: 0 })]));
    addon.Book = { openPath() {}, openBytes() {} };
    addon.Write = { path() {}, bytes() {} };
    delete addon.${name};
    module.exports = addon;
  `);
}
