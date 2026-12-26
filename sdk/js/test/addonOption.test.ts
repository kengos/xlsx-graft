/** Every constructor uses the addon its `addon` option names, unless `XLSX_GRAFT_ADDON` is set. */

import { afterEach, describe, expect, it, vi } from 'vitest';
import { Verifier, Viewer, Writer } from '../src/index.js';
import { engineAddon, fixture } from './support/engine.js';
import { NO_ADDON } from './support/refusedOptions.js';

const TABLE = fixture('table.xlsx');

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
