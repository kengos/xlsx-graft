/** The time zone in which a write session writes a `Date` of a cell. */

import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Writer, type WriteSession } from '../src/index.js';
import { fixture } from './support/engine.js';
import { output } from './support/session.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const MERGED = fixture('merged.xlsx');
const AT = new Date('2026-12-15T13:45:30.250Z');
const TOKYO = { timezone: 'Asia/Tokyo' };
const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
  vi.restoreAllMocks();
});

const added = (book: WriteSession): void => {
  book.addSheet('S');
  book.rows('S', [[AT]]);
  book.cell('S', 'A2', AT);
};
const had = (book: WriteSession): void => {
  book.appendRows('Sheet1', [[AT]]);
  book.cell('Sheet1', 'A1', AT);
};

const data = () => readFileSync(MERGED);

const entries: [string, (build: (book: WriteSession) => void) => unknown, typeof added][] = [
  ['create', (build) => writer.create(output(), TOKYO, build), added],
  ['createBytes', (build) => writer.createBytes(TOKYO, build), added],
  ['open', (build) => writer.open(MERGED, output(), TOKYO, build), had],
  ['openBytes', (build) => writer.openBytes(data(), TOKYO, build), had],
  ['createAsync', (build) => writer.createAsync(output(), TOKYO, async (b) => build(b)), added],
  ['createBytesAsync', (build) => writer.createBytesAsync(TOKYO, async (b) => build(b)), added],
  ['openAsync', (build) => writer.openAsync(MERGED, output(), TOKYO, async (b) => build(b)), had],
  ['openBytesAsync', (build) => writer.openBytesAsync(data(), TOKYO, async (b) => build(b)), had],
];

describe('a Date of a cell', () => {
  it.each(entries)('is the wall clock of `timezone` in %s', async (_, run, build) => {
    await run(build);
    expect(spy.sent().match(/"datetime":"[^"]*"/g)).toEqual([
      '"datetime":"2026-12-15T22:45:30.250"',
      '"datetime":"2026-12-15T22:45:30.250"',
    ]);
  });

  it('is the wall clock of UTC when no `timezone` is given', () => {
    writer.createBytes(added);
    expect(spy.sent().match(/"datetime":"[^"]*"/g)).toEqual([
      '"datetime":"2026-12-15T13:45:30.250"',
      '"datetime":"2026-12-15T13:45:30.250"',
    ]);
  });

  it('is placed with one zone for the whole call of the entry', () => {
    const format = vi.spyOn(Intl, 'DateTimeFormat');
    writer.createBytes(TOKYO, (book) => {
      book.addSheet('S');
      book.rows(
        'S',
        Array.from({ length: 50 }, () => [AT]),
      );
      for (let row = 51; row <= 100; row++) {
        book.cell('S', `A${row}`, AT);
      }
    });
    expect(format).toHaveBeenCalledOnce();
  });
});
