/** Every constructor uses the addon its `addon` option names, unless `XLSX_GRAFT_ADDON` is set. */

import { afterEach, describe, expect, it, vi } from 'vitest';
import { Verifier, Viewer, version, Writer, XlsxReader } from '../src/index.js';
import { addonFile, addonWithout } from './support/brokenAddon.js';
import { engineAddon, fixture } from './support/engine.js';
import { NO_ADDON } from './support/refusedOptions.js';
import { thrown } from './support/thrown.js';

const TABLE = fixture('table.xlsx');

/** What the message says of an addon that `XLSX_GRAFT_ADDON` or the option names. */
const ENVIRONMENT =
  'XLSX_GRAFT_ADDON names it, and wins over the `addon` option and the installed package. ' +
  'Set it to the path of an xlsx_graft.node addon of the same version as this package, ' +
  'built for this system, or ' +
  'unset it to use the `addon` option or the installed package';
const OPTION =
  'the `addon` option names it. ' +
  'Set it to the path of an xlsx_graft.node addon of the same version as this package, ' +
  'built for this system';

afterEach(() => {
  vi.unstubAllEnvs();
});

/** The addon's path, `XLSX_GRAFT_ADDON` being unset from here on. */
function onlyOption(): string {
  const addon = engineAddon();
  vi.stubEnv('XLSX_GRAFT_ADDON', '');
  return addon;
}

describe('the addon option when XLSX_GRAFT_ADDON is unset', () => {
  it('is what a Viewer loads', () => {
    const addon = onlyOption();
    expect(new Viewer({ addon }).tree(TABLE).success).toBe(true);
  });

  it('is what a Verifier loads', () => {
    const addon = onlyOption();
    expect(new Verifier({ addon }).verify(TABLE).success).toBe(true);
  });

  it('is what a Writer loads', () => {
    const addon = onlyOption();
    const result = new Writer({ addon }).createBytes((book) => book.addSheet('Sheet1'));
    expect(result.success).toBe(true);
  });
});

describe('the addon option when XLSX_GRAFT_ADDON is set', () => {
  it.each([
    ['a Viewer', () => new Viewer({ addon: NO_ADDON })],
    ['a Verifier', () => new Verifier({ addon: NO_ADDON })],
    ['a Writer', () => new Writer({ addon: NO_ADDON })],
  ])('is not what %s loads', (_, make) => {
    vi.stubEnv('XLSX_GRAFT_ADDON', engineAddon());
    expect(make).not.toThrow();
  });
});

describe('an addon that this package cannot use', () => {
  type Call = (addon: string | null) => unknown;
  const load: Call = (addon) => version({ addon });
  const open: Call = (addon) => XlsxReader.open(TABLE, { addon }, () => 1);
  const entries: [string, Call, string[]][] = [
    ['version', load, ['version']],
    [
      'new Viewer',
      (addon) => new Viewer({ addon }),
      ['treePath', 'treeBytes', 'describeSheetPath', 'describeSheetBytes'],
    ],
    [
      'new Verifier',
      (addon) => new Verifier({ addon }),
      ['verifyPath', 'verifyBytes', 'checkPolicy'],
    ],
    ['new Writer', (addon) => new Writer({ addon }), ['Write.path', 'Write.bytes', 'checkPolicy']],
    ['XlsxReader.open', open, ['Book.openPath', 'Book.openBytes']],
  ];

  it.each(entries.flatMap(([entry, call, names]) => names.map((name) => [entry, name, call])))(
    'is said to lack the one function it lacks: %s, %s',
    (_, name, call) => {
      vi.stubEnv('XLSX_GRAFT_ADDON', '');
      const path = addonWithout(name as string);
      expect(thrown(() => (call as Call)(path))).toEqual([
        'LibraryNotFoundError',
        `${path} exports no \`${name}\`; ${OPTION}`,
      ]);
    },
  );

  it.each([
    ['nothing', 'module.exports = {};', '`version`, `Book.openPath`, or `Book.openBytes`'],
    ['null', 'module.exports = null;', '`version`, `Book.openPath`, or `Book.openBytes`'],
    ['version alone', 'module.exports = { version() {} };', '`Book.openPath` or `Book.openBytes`'],
    [
      'values that are not functions',
      'module.exports = { version: 1, Book: { openPath: {}, openBytes() {} } };',
      '`version` or `Book.openPath`',
    ],
  ])('is said to lack every function it lacks when it exports %s', (_, source, names) => {
    vi.stubEnv('XLSX_GRAFT_ADDON', '');
    const path = addonFile(source);
    expect(thrown(() => open(path))).toEqual([
      'LibraryNotFoundError',
      `${path} exports no ${names}; ${OPTION}`,
    ]);
  });

  it.each(entries)(
    'is said to win over the option when XLSX_GRAFT_ADDON names it: %s',
    (_, call, [name]) => {
      const addon = engineAddon();
      const path = addonWithout(name as string);
      vi.stubEnv('XLSX_GRAFT_ADDON', path);
      expect(thrown(() => call(addon))).toEqual([
        'LibraryNotFoundError',
        `${path} exports no \`${name}\`; ${ENVIRONMENT}`,
      ]);
    },
  );

  // What Node.js says is last: its "Require stack" is long.
  it.each(entries)(
    'is named, with how to set it right, before what Node.js says: %s',
    (_, call) => {
      const addon = engineAddon();
      vi.stubEnv('XLSX_GRAFT_ADDON', NO_ADDON);
      const node = `Error: Cannot find module '${NO_ADDON}'\nRequire stack:\n`;
      const [name, message] = thrown(() => call(addon));
      expect(name).toBe('LibraryNotFoundError');
      expect(message.split(node)[0]).toBe(`${NO_ADDON} could not be loaded; ${ENVIRONMENT}.\n\n`);
      vi.stubEnv('XLSX_GRAFT_ADDON', '');
      const [, chosenByOption] = thrown(() => call(NO_ADDON));
      expect(chosenByOption.split(node)[0]).toBe(`${NO_ADDON} could not be loaded; ${OPTION}.\n\n`);
    },
  );

  it('is not used once XLSX_GRAFT_ADDON is unset, as the message says to', () => {
    const addon = engineAddon();
    vi.stubEnv('XLSX_GRAFT_ADDON', NO_ADDON);
    expect(() => load(addon)).toThrow('unset it');
    vi.stubEnv('XLSX_GRAFT_ADDON', undefined);
    expect(version({ addon }).success).toBe(true);
  });
});
