import { describe, expect, it } from 'vitest';
import * as cellOp from '../src/cellOp.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const UTC = new Zone('UTC');
const start = '{"op":"cell","sheet":"S","at":"A1"';

describe('cellOp.cell', () => {
  it('writes the members of the value, then `replaceFormat` of the options', () => {
    expect(cellOp.cell('S', 'A1', 1, { style: 'a', replaceFormat: true }, UTC)).toBe(
      `${start},"value":1,"style":"a","replaceFormat":true}`,
    );
    expect(cellOp.cell('S', 'A1', null, undefined, UTC)).toBe(`${start},"value":null}`);
  });

  it('writes `replaceFormat` once, that of the options unless it is null', () => {
    const cell = { replaceFormat: false, value: 1 };
    expect(cellOp.cell('S', 'A1', cell, { replaceFormat: true }, UTC)).toBe(
      `${start},"replaceFormat":true,"value":1}`,
    );
    expect(cellOp.cell('S', 'A1', cell, { replaceFormat: null }, UTC)).toBe(
      `${start},"replaceFormat":false,"value":1}`,
    );
  });

  it('writes a Date as the wall clock of the zone', () => {
    const at = new Date('2026-12-15T00:00:00Z');
    expect(cellOp.cell('S', 'A1', at, null, new Zone('Asia/Tokyo'))).toBe(
      `${start},"datetime":"2026-12-15T09:00:00.000"}`,
    );
  });
});

describe('cellOp.style', () => {
  it('writes a cell op with no value', () => {
    expect(cellOp.style('S', 'A1', 'a', undefined)).toBe(`${start},"style":"a"}`);
    expect(cellOp.style('S', 'A1', 'a', { replaceFormat: false })).toBe(
      `${start},"style":"a","replaceFormat":false}`,
    );
  });

  it('names the style, not the sheet, in the TypeError when both are undefined', () => {
    expect(thrown(() => cellOp.style(undefined, 'A1', undefined, undefined))).toEqual([
      'TypeError',
      '`style` is undefined: `styleCell` takes the name of a style',
    ]);
  });
});
