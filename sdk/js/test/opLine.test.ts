import { describe, expect, it } from 'vitest';
import * as opLine from '../src/opLine.js';
import { thrown } from './support/thrown.js';

describe('opLine.text', () => {
  it('writes `op`, then the required keys, then the given ones', () => {
    expect(opLine.text('moveSheet', { sheet: 'S', position: 1 }, { x: null })).toBe(
      '{"op":"moveSheet","sheet":"S","position":1,"x":null}',
    );
    expect(opLine.text('deleteSheet', { sheet: 'S' })).toBe('{"op":"deleteSheet","sheet":"S"}');
  });

  it('writes a given key once, in the place of the required key of the same name', () => {
    expect(opLine.text('cell', { a: 1, b: 2 }, { a: 3 })).toBe('{"op":"cell","a":3,"b":2}');
  });

  it('leaves out an undefined key inside a given value, at any depth', () => {
    expect(
      opLine.text('style', {}, { font: { size: undefined, color: { tint: undefined } } }),
    ).toBe('{"op":"style","font":{"color":{}}}');
  });

  it.each<[string, () => string, string, string]>([
    [
      'a required key that is undefined',
      () => opLine.text('a', { name: undefined }),
      'TypeError',
      'the value at "/name" is undefined, which is no JSON value',
    ],
    [
      'an undefined key inside a required value',
      () => opLine.text('a', { sheet: { x: undefined } }),
      'TypeError',
      'the value at "/sheet/x" is undefined, which is no JSON value',
    ],
    [
      'an undefined element of an array inside a given value',
      () => opLine.text('a', {}, { columns: [undefined] }),
      'TypeError',
      'the value at "/columns/0" is undefined, which is no JSON value',
    ],
    [
      'a given value that is NaN',
      () => opLine.text('a', {}, { width: Number.NaN }),
      'RangeError',
      'the value at "/width" is NaN, which JSON has no number for',
    ],
  ])('refuses %s', (_, call, type, message) => {
    expect(thrown(call)).toEqual([type, message]);
  });
});
