import { describe, expect, it } from 'vitest';
import { CalendarDate } from '../src/index.js';
import * as taggedCell from '../src/taggedCell.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const utc = new Zone('UTC');
const members = (value: unknown, style?: string | null): string =>
  JSON.stringify(taggedCell.members(value, style, utc));

describe('taggedCell.members', () => {
  it('gives the members of a tagged cell, and `value` for a plain one', () => {
    expect([
      members(null),
      members('a'),
      members(1),
      members(new CalendarDate(2026, 1, 2)),
      members({ formula: 'A1' }),
      members({}),
    ]).toEqual([
      '{"value":null}',
      '{"value":"a"}',
      '{"value":1}',
      '{"date":"2026-01-02"}',
      '{"formula":"A1"}',
      '{}',
    ]);
  });

  it('adds style after the members, unless it is null or undefined', () => {
    expect([
      members(1, 'Head'),
      members({ string: 'a' }, ''),
      members(1, null),
      members(1, undefined),
      members({ number: 1, style: 'Own' }),
      members({ number: 1, style: undefined }, 'Head'),
    ]).toEqual([
      '{"value":1,"style":"Head"}',
      '{"string":"a","style":""}',
      '{"value":1}',
      '{"value":1}',
      '{"number":1,"style":"Own"}',
      '{"number":1,"style":"Head"}',
    ]);
  });

  it('writes a Date as the wall-clock time in the zone given', () => {
    const date = new Date('2024-01-31T12:34:56.789Z');
    const given = taggedCell.members(date, 'Day', new Zone('Asia/Tokyo'));
    expect(JSON.stringify(given)).toBe('{"datetime":"2024-01-31T21:34:56.789","style":"Day"}');
  });

  it('returns a new object for the cell it is given', () => {
    const cell = { number: 1 };
    const given = taggedCell.members(cell, 'Head', utc);
    expect([given === cell, cell]).toEqual([false, { number: 1 }]);
  });

  it.each([
    ['a string', 'Own'],
    ['null', null],
  ])('refuses a style given twice, the one of the cell being %s', (_, own) => {
    expect(thrown(() => members({ number: 1, style: own }, 'Head'))).toEqual([
      'TypeError',
      'the cell has a `style`, and `style` is given in the options too',
    ]);
  });

  it('names /value in the error for a cell value that is refused', () => {
    expect(thrown(() => members(undefined))).toEqual([
      'TypeError',
      'the value at "/value" is undefined; an empty cell is null',
    ]);
  });
});
