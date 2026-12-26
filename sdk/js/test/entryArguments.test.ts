/** What every entry does with `data` and a path it cannot take. */

import { pathToFileURL } from 'node:url';
import { runInNewContext } from 'node:vm';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  type SheetRequest,
  Verifier,
  type VerifyRules,
  Viewer,
  Writer,
  XlsxReader,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { thrown } from './support/thrown.js';

const TABLE = fixture('table.xlsx');
const MISSING = '/nowhere/book.xlsx';

const verifier = new Verifier();
const viewer = new Viewer();
const writer = new Writer();

/** Called by no entry that refuses an argument. */
const callback = vi.fn();

afterEach(() => {
  const { calls } = callback.mock;
  callback.mockClear();
  expect(calls).toEqual([]);
});

describe('data that is not a Uint8Array', () => {
  const entries: [string, (data: never) => unknown][] = [
    ['Verifier#verifyBytes', (data) => verifier.verifyBytes(data)],
    ['Viewer#treeBytes', (data) => viewer.treeBytes(data)],
    ['Viewer#describeSheetBytes', (data) => viewer.describeSheetBytes(data)],
    ['XlsxReader.openBytes', (data) => XlsxReader.openBytes(data, callback)],
    ['Writer#openBytes', (data) => writer.openBytes(data, callback)],
  ];
  const values: [string, unknown][] = [
    ['undefined', undefined],
    ['null', null],
    ['a string', 'PK'],
    ['an array', [80, 75]],
    ['an ArrayBuffer', new ArrayBuffer(4)],
    ['a DataView', new DataView(new ArrayBuffer(4))],
    ['a Uint16Array', new Uint16Array(2)],
    ['a Uint8ClampedArray', new Uint8ClampedArray(4)],
    [
      'an object with the keys of a Uint8Array',
      { buffer: new ArrayBuffer(4), byteOffset: 0, byteLength: 4 },
    ],
  ];

  describe.each(entries)('given to %s', (_, call) => {
    it.each(values)('is a TypeError: %s', (_name, data) => {
      expect(thrown(() => call(data as never))).toEqual([
        'TypeError',
        '`data` is not a Uint8Array',
      ]);
    });
  });

  it('is reported after the rules and the request', () => {
    const data = null as never;
    const rules = { target: [] } as VerifyRules;
    const request = { maxRow: 1 } as SheetRequest;
    expect(thrown(() => verifier.verifyBytes(data, rules))).toEqual([
      'TypeError',
      '`rules` has no key `target`',
    ]);
    expect(thrown(() => viewer.describeSheetBytes(data, request))).toEqual([
      'TypeError',
      '`request` has no key `maxRow`',
    ]);
  });

  it('is not a Uint8Array of another realm, which is read', () => {
    const data = runInNewContext('new Uint8Array(4)') as Uint8Array;
    expect(data).not.toBeInstanceOf(Uint8Array);
    expect(viewer.treeBytes(data).value?.parts).toEqual([]);
  });
});

describe('a path that gives no file name', () => {
  const entries: [string, string, (path: never) => unknown][] = [
    ['Verifier#verify', 'path', (path) => verifier.verify(path)],
    ['Viewer#tree', 'path', (path) => viewer.tree(path)],
    ['Viewer#describeSheet', 'path', (path) => viewer.describeSheet(path)],
    ['XlsxReader.open', 'path', (path) => XlsxReader.open(path, callback)],
    ['Writer#create', 'output', (path) => writer.create(path, callback)],
    ['Writer#open, the input', 'input', (path) => writer.open(path, MISSING, callback)],
    ['Writer#open, the output', 'output', (path) => writer.open(TABLE, path, callback)],
  ];

  describe.each(entries)('given to %s', (_, argument, call) => {
    it.each<[string, unknown]>([
      ['undefined', undefined],
      ['null', null],
      ['a number', 5],
      ['an object', { href: 'file:///tmp/book.xlsx' }],
      ['a Buffer instance', Buffer.from('/tmp/book.xlsx')],
      ['a String instance', new String('/tmp/book.xlsx')],
    ])('is a TypeError that names the argument: %s', (kind, path) => {
      expect(thrown(() => call(path as never))).toEqual([
        'TypeError',
        `\`${argument}\` is ${kind}, not a string or a \`file:\` URL`,
      ]);
    });

    it.each([
      ['file:///tmp/100%.xlsx', 'URIError: URI malformed'],
      ['file:///tmp/caf%E9.xlsx', 'URIError: URI malformed'],
      [
        'https://example.com/book.xlsx',
        'TypeError [ERR_INVALID_URL_SCHEME]: The URL must be of scheme file',
      ],
      [
        'file:///tmp/a%2Fb.xlsx',
        'TypeError [ERR_INVALID_FILE_URL_PATH]: File URL path must not include encoded / characters',
      ],
    ])('is a TypeError that names the argument and says what to do: %s', (href, reason) => {
      const error = caught(() => call(new URL(href) as never)) as TypeError;
      expect(error.constructor).toBe(TypeError);
      expect(error.message).toBe(
        `\`${argument}\` is a URL that Node.js makes no path of (${reason}): ` +
          'make the URL of a file with `pathToFileURL` of `node:url`',
      );
      expect((error.cause as Error).name).toBe(reason.split(/\W/)[0]);
    });
  });

  it('is not a URL that pathToFileURL makes', () => {
    expect(viewer.tree(pathToFileURL('/nowhere/100%.xlsx')).error?.message).toContain(
      '/nowhere/100%.xlsx',
    );
  });

  it('rejects the promise of an Async entry', async () => {
    await expect(writer.createAsync(5 as never, callback)).rejects.toThrow(
      new TypeError('`output` is a number, not a string or a `file:` URL'),
    );
  });
});

function caught(call: () => unknown): unknown {
  try {
    call();
  } catch (error) {
    return error;
  }
  throw new Error('nothing was thrown');
}
