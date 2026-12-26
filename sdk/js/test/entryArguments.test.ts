/** What every entry does with `data` that is not a Uint8Array. */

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
import { thrown } from './support/thrown.js';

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
