/**
 * The text of the caller in the message of an exception: on one line, without
 * control characters, and cut at 200 characters.
 */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  type AsyncWriteSession,
  Verifier,
  Writer,
  type WriteSession,
  XlsxReader,
} from '../src/index.js';
import { manual, settled } from './support/promises.js';
import { output } from './support/session.js';
import { thrown } from './support/thrown.js';
import * as workbook from './support/workbook.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const BYTES = workbook.xlsx(workbook.worksheet('Data'));
const x = (count: number): string => 'x'.repeat(count);
const long = '表'.repeat(300);
const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

/** What `call` throws inside the `build` of a write. */
function inBuild(call: (book: WriteSession) => void): [string, string] {
  let caught: [string, string] = ['', ''];
  writer.create(output(), (book) => {
    caught = thrown(() => call(book));
  });
  return caught;
}

describe('the pointer of a value', () => {
  const nan = 'is NaN, which JSON has no number for';

  it.each<[string, string, string]>([
    ['a key with a line break', 'a\nb', '/a b'],
    ['a key with characters of a terminal', 'a\x1b[31m\u{202E}b\u{2028}c', '/a [31m b c'],
    ['a key with spaces at both ends', ' a  b ', '/ a  b '],
    ['a key with ~ and /', 'a~/\n', '/a~0~1 '],
    ['a pointer of 200 characters', x(199), `/${x(199)}`],
    ['a pointer of 201 characters', x(200), `/${x(199)}...`],
    ['a 200th character of two code units', `${x(198)}😀y`, `/${x(198)}😀...`],
    ['a long key', long, `/${'表'.repeat(199)}...`],
  ])('is on one line and cut: %s', (_, key, pointer) => {
    expect(inBuild((book) => book.rawOp({ op: 'x', [key]: NaN }))).toEqual([
      'RangeError',
      `the value at "${pointer}" ${nan}`,
    ]);
  });

  it('is cut as a whole, not key by key', () => {
    let value: unknown = NaN;
    for (let i = 0; i < 100; i++) {
      value = { ab: value };
    }
    expect(inBuild((book) => book.rawOp(value as never))).toEqual([
      'RangeError',
      `the value at "${'/ab'.repeat(66)}/a..." ${nan}`,
    ]);
  });

  it('is so in the message for a value of the policy', () => {
    expect(thrown(() => new Verifier({ policy: { 'a\nb': NaN } }))).toEqual([
      'RangeError',
      `the value at "/policy/a b" ${nan}`,
    ]);
  });
});

describe('the description of a symbol key', () => {
  const symbol = Symbol(`a\n${long}`);
  const shown = `Symbol(a ${'表'.repeat(191)}...`;

  it('is on one line and cut after the pointer of a value', () => {
    expect(inBuild((book) => book.rawOp({ op: 'x', 'a\nb': { [symbol]: 1 } } as never))).toEqual([
      'TypeError',
      `the value at "/a b" has the symbol key ${shown}`,
    ]);
  });

  it('is on one line and cut for a key of options', () => {
    expect(thrown(() => new Verifier({ [symbol]: 1 } as never))).toEqual([
      'TypeError',
      `\`options\` has no key ${shown}`,
    ]);
  });
});

describe('a key that options do not have', () => {
  it.each<[string, string, string]>([
    ['with a line break and spaces', ' a\r\nb ', ' a b '],
    ['of 200 characters', x(200), x(200)],
    ['of 201 characters', x(201), `${x(200)}...`],
    ['with a 200th character of two code units', `${x(199)}😀y`, `${x(199)}😀...`],
  ])('is on one line and cut: %s', (_, key, shown) => {
    expect(thrown(() => new Verifier({ [key]: 1 } as never))).toEqual([
      'TypeError',
      `\`options\` has no key \`${shown}\``,
    ]);
  });

  it('is cut in the options of a write too, and its closing backquote stays', () => {
    expect(thrown(() => writer.create(output(), { [long]: 1 } as never, () => {}))).toEqual([
      'TypeError',
      `\`options\` has no key \`${'表'.repeat(200)}...\``,
    ]);
  });
});

describe('what is given as a sheet', () => {
  it.each<[string, string, string]>([
    ['with a line break', 'I\nJ', 'I J'],
    ['of 200 characters', x(200), x(200)],
    ['that is long', long, `${'表'.repeat(200)}...`],
    ['with a 200th character of two code units', `${x(199)}😀y`, `${x(199)}😀...`],
  ])('is on one line and cut when its text is %s', (_, text, shown) => {
    const which = { toString: () => text };
    const call = () =>
      XlsxReader.openBytes(BYTES, (book) => thrown(() => book.sheet(which as never))).value;
    expect(call()).toEqual(['TypeError', `a sheet is a name or an index from 0, not ${shown}`]);
  });
});

describe('a timezone Intl does not take', () => {
  const no = 'is no zone Intl takes (RangeError: Invalid time zone specified:';
  // What is left of the error of Intl after `RangeError: Invalid time zone
  // specified: `, which has 41 characters.
  const rest = (character: string): string => character.repeat(159);

  it.each<[string, string, string]>([
    ['a line break', 'a\nb', `timezone "a\\nb" ${no} a b)`],
    [
      'characters that JSON does not escape',
      'a\u{202E}b\u{2028}c',
      `timezone "a b c" ${no} a b c)`,
    ],
    ['spaces at both ends', ' Mars ', `timezone " Mars " ${no}  Mars )`],
    ['a long name', long, `timezone "${'表'.repeat(199)}... ${no} ${rest('表')}...)`],
    [
      'a 200th character of two code units',
      `${x(198)}😀y`,
      `timezone "${x(198)}😀... ${no} ${x(159)}...)`,
    ],
  ])('is on one line and cut in the message: %s', (_, timezone, message) => {
    const expected = ['RangeError', message];
    expect(thrown(() => XlsxReader.openBytes(BYTES, { timezone }, () => 1))).toEqual(expected);
    expect(thrown(() => writer.create(output(), { timezone }, () => {}))).toEqual(expected);
  });
});

describe('the sheet of a row method that is still reading', () => {
  it.each<[string, string, string]>([
    ['with characters JSON does not escape', 'a\u{202E}b\u{2028}c', '"a b c"'],
    ['with a line break', 'a\nb', '"a\\nb"'],
    ['that is long', long, `"${'表'.repeat(199)}...`],
  ])('is on one line and cut: %s', async (_, name, shown) => {
    let early: [string, string] = ['', ''];
    const outcome = await settled(
      writer.createAsync(output(), async (book: AsyncWriteSession) => {
        const source = manual();
        book.rows(name, source.rows).catch(() => {});
        early = thrown(() => book.addSheet('S'));
      }),
    );
    expect(early).toEqual([
      'TypeError',
      `\`rows\` on the sheet ${shown} (call 0) is still reading its async iterable, so nothing ` +
        'was sent for this call: await the promise `rows` returned before the next op',
    ]);
    expect((outcome[1] as Error).message).toBe(
      `\`build\` ended while \`rows\` on the sheet ${shown} (call 0) was still reading its ` +
        'async iterable: nothing was saved; await the promise `rows` returns',
    );
  });
});
