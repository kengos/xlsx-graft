import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as writeDate from '../src/writeDate.js';

describe('writeDate.text', () => {
  it.each([
    ['2026-12-15T09:30:05.999+09:00', '2026-12-15T00:30:05Z'],
    ['1969-12-31T23:59:59.500Z', '1969-12-31T23:59:59Z'],
    ['0001-01-01T00:00:00Z', '0001-01-01T00:00:00Z'],
    ['9999-12-31T23:59:59.999Z', '9999-12-31T23:59:59Z'],
  ])('writes %s as %s', (given, written) => {
    expect(writeDate.text(new Date(given), 'created')).toBe(written);
  });

  it('writes a Date of another realm', () => {
    expect(writeDate.text(runInNewContext('new Date(0)'), 'created')).toBe('1970-01-01T00:00:00Z');
  });

  it('returns null for null and undefined', () => {
    expect([writeDate.text(null, 'created'), writeDate.text(undefined, 'created')]).toEqual([
      null,
      null,
    ]);
  });

  it.each([
    ['the year 0', new Date('0000-12-31T23:59:59.999Z')],
    ['the year -1', new Date('-000001-12-31T23:59:59Z')],
    ['the year 10000', new Date('+010000-01-01T00:00:00Z')],
    ['an invalid Date', new Date(Number.NaN)],
  ])('throws a RangeError for %s', (_, date) => {
    expect(() => writeDate.text(date, 'modified')).toThrow(RangeError);
    expect(() => writeDate.text(date, 'modified')).toThrow('`modified`');
  });

  it.each(['2026-12-15', 0, {}])('throws a TypeError for %o, which is not a Date', (value) => {
    expect(() => writeDate.text(value, 'created')).toThrow(TypeError);
  });
});
