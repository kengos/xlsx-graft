import { describe, expect, it } from 'vitest';
import { Cell } from '../src/cell.js';
import { CalendarDate, CellError } from '../src/index.js';
import { thrown } from './support/thrown.js';

const json = (cell: unknown): string => JSON.stringify(cell);

const taken = 'the functions of `Cell` take null, a string, a number or a boolean';

describe('each function of Cell', () => {
  it('returns the tag of its name, then style', () => {
    const style = { style: 'Head' };
    expect(
      json([
        Cell.string('007'),
        Cell.number(3),
        Cell.bool(true),
        Cell.date('2026-12-15'),
        Cell.time('13:45:30.250'),
        Cell.datetime('2026-12-15T13:45:30.250'),
        Cell.duration('36:15:00'),
        Cell.error('#N/A'),
        Cell.value(null),
        Cell.formula('SUM(B2:B9)'),
      ]),
    ).toBe(
      '[{"string":"007"},{"number":3},{"bool":true},{"date":"2026-12-15"},' +
        '{"time":"13:45:30.250"},{"datetime":"2026-12-15T13:45:30.250"},' +
        '{"duration":"36:15:00"},{"error":"#N/A"},{"value":null},{"formula":"SUM(B2:B9)"}]',
    );
    expect(
      json([
        Cell.string('a', style),
        Cell.number(3, style),
        Cell.bool(false, style),
        Cell.date('d', style),
        Cell.time('t', style),
        Cell.datetime('dt', style),
        Cell.duration('du', style),
        Cell.error('#N/A', style),
        Cell.value('v', style),
        Cell.formula('A1', style),
      ]),
    ).toBe(
      '[{"string":"a","style":"Head"},{"number":3,"style":"Head"},{"bool":false,"style":"Head"},' +
        '{"date":"d","style":"Head"},{"time":"t","style":"Head"},' +
        '{"datetime":"dt","style":"Head"},{"duration":"du","style":"Head"},' +
        '{"error":"#N/A","style":"Head"},{"value":"v","style":"Head"},' +
        '{"formula":"A1","style":"Head"}]',
    );
  });

  it('returns a new frozen object for each call, and Cell itself is frozen', () => {
    const made = [Cell.number(1), Cell.number(1)];
    expect([Object.isFrozen(Cell), Object.isFrozen(made[0]), made[0] === made[1]]).toEqual([
      true,
      true,
      false,
    ]);
  });

  it('adds no key for a style of null or undefined, and adds an empty one', () => {
    expect(
      json([
        Cell.number(1, null),
        Cell.number(1, undefined),
        Cell.number(1, {}),
        Cell.number(1, { style: null }),
        Cell.number(1, { style: undefined }),
        Cell.number(1, { style: '' }),
      ]),
    ).toBe(
      '[{"number":1},{"number":1},{"number":1},{"number":1},{"number":1},{"number":1,"style":""}]',
    );
  });

  it('orders the keys of a formula as formula, result, array, style', () => {
    const options = { style: 'Head', array: 'A1:A3', result: 6 };
    expect(json(Cell.formula('SUM(B2:B9)', options))).toBe(
      '{"formula":"SUM(B2:B9)","result":6,"array":"A1:A3","style":"Head"}',
    );
    expect(
      json([
        Cell.formula('a', { result: false }),
        Cell.formula('a', { result: 0 }),
        Cell.formula('a', { result: '' }),
        Cell.formula('a', { result: null, array: null, style: null }),
      ]),
    ).toBe(
      '[{"formula":"a","result":false},{"formula":"a","result":0},{"formula":"a","result":""},' +
        '{"formula":"a"}]',
    );
  });

  it('sends a null value, and a primitive value of another type, as it is', () => {
    expect(
      json([
        Cell.string(null as never),
        Cell.number('1' as never),
        Cell.bool(1 as never),
        Cell.error(null as never),
        Cell.formula(null as never),
        Cell.duration(null as never),
        Cell.duration(true as never),
        Cell.number(1, { style: 2 as never }),
      ]),
    ).toBe(
      '[{"string":null},{"number":"1"},{"bool":1},{"error":null},{"formula":null},' +
        '{"duration":null},{"duration":true},{"number":1,"style":2}]',
    );
  });

  it.each<[string, () => unknown, [string, string]]>([
    [
      'undefined',
      () => Cell.string(undefined as never),
      ['TypeError', 'the value at "/string" is undefined; an empty cell is null'],
    ],
    [
      'a BigInt',
      () => Cell.number(1n as never),
      [
        'TypeError',
        'the value at "/number" is a bigint; give Number(v), or Cell.string(String(v)) to keep ' +
          'its digits',
      ],
    ],
    [
      'a BigInt as a style',
      () => Cell.number(1, { style: 1n as never }),
      ['TypeError', `the value at "/style" is a bigint; ${taken}`],
    ],
    [
      'a BigInt as a result',
      () => Cell.formula('a', { result: 1n as never }),
      ['TypeError', `the value at "/result" is a bigint; ${taken}`],
    ],
    [
      'a BigInt as the option `array`',
      () => Cell.formula('a', { array: 1n as never }),
      ['TypeError', `the value at "/array" is a bigint; ${taken}`],
    ],
    [
      'an object',
      () => Cell.value({} as never),
      ['TypeError', `the value at "/value" is an object; ${taken}`],
    ],
    [
      'a CalendarDate',
      () => Cell.date(new CalendarDate(2026, 1, 2) as never),
      ['TypeError', `the value at "/date" is a CalendarDate instance; ${taken}`],
    ],
    [
      'a CellError',
      () => Cell.error(new CellError('#N/A') as never),
      ['TypeError', `the value at "/error" is a CellError instance; ${taken}`],
    ],
    [
      'a function as a style',
      () => Cell.number(1, { style: (() => 'a') as never }),
      ['TypeError', `the value at "/style" is a function; ${taken}`],
    ],
    [
      'a symbol as a result',
      () => Cell.formula('a', { result: Symbol('s') as never }),
      ['TypeError', `the value at "/result" is a symbol; ${taken}`],
    ],
    [
      'an array as the option `array`',
      () => Cell.formula('a', { array: [] as never }),
      ['TypeError', `the value at "/array" is an array; ${taken}`],
    ],
    [
      'NaN',
      () => Cell.number(Number.NaN),
      ['RangeError', 'the value at "/number" is NaN, which JSON has no number for'],
    ],
    [
      'an infinity as a result',
      () => Cell.formula('a', { result: 1 / 0 }),
      ['RangeError', 'the value at "/result" is Infinity, which JSON has no number for'],
    ],
    [
      'a lone surrogate as a style',
      () => Cell.number(1, { style: '\uD800' }),
      ['RangeError', 'the value at "/style" is a string with a lone surrogate'],
    ],
    [
      'a lone surrogate as the option `array`',
      () => Cell.formula('a', { array: '\uD800' }),
      ['RangeError', 'the value at "/array" is a string with a lone surrogate'],
    ],
    [
      'an unknown option',
      () => Cell.number(1, { styel: 'a' } as never),
      ['TypeError', '`options` has no key `styel`'],
    ],
    [
      'result given to a function other than formula',
      () => Cell.number(1, { result: 1 } as never),
      ['TypeError', '`options` has no key `result`'],
    ],
    [
      'options that are a string',
      () => Cell.string('a', 'Head' as never),
      ['TypeError', '`options` is not an object'],
    ],
    [
      'options that are a Map',
      () => Cell.string('a', new Map([['style', 'x']]) as never),
      ['TypeError', '`options` is a Map instance, not a plain object'],
    ],
    [
      'the index Array.map gives as options',
      () => ['a'].map(Cell.string as never),
      ['TypeError', '`options` is not an object'],
    ],
  ])('refuses %s', (_, call, expected) => {
    expect(thrown(call)).toEqual(expected);
  });
});
