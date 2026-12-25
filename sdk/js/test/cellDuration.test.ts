import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import { Cell } from '../src/cell.js';
import type { TaggedCell } from '../src/index.js';
import { thrown } from './support/thrown.js';

const json = (cell: unknown): string => JSON.stringify(cell);

describe('Cell.duration', () => {
  it('writes milliseconds as h:mm:ss.sss, truncated toward zero', () => {
    const milliseconds = [0, 1, 999.9, 129_600_250, -1500, -0.5];
    expect(json(milliseconds.map((v) => Cell.duration({ milliseconds: v })))).toBe(
      '[{"duration":"0:00:00.000"},{"duration":"0:00:00.001"},{"duration":"0:00:00.999"},' +
        '{"duration":"36:00:00.250"},{"duration":"-0:00:01.500"},{"duration":"0:00:00.000"}]',
    );
    expect(json(Cell.duration({ milliseconds: 1 }, { style: 'Time' }))).toBe(
      '{"duration":"0:00:00.001","style":"Time"}',
    );
  });

  it('takes an object with no prototype or of another realm', () => {
    const bare = Object.assign(Object.create(null), { milliseconds: 1000 });
    const foreign = runInNewContext('({ milliseconds: 2000 })');
    expect(json([Cell.duration(bare), Cell.duration(foreign)])).toBe(
      '[{"duration":"0:00:01.000"},{"duration":"0:00:02.000"}]',
    );
  });

  const forms = "give a text such as '36:15:00', or { milliseconds: v }";

  it.each<[string, unknown, [string, string]]>([
    ['a bigint', 1n, ['TypeError', `Cell.duration takes no bigint; ${forms}`]],
    ['a symbol', Symbol('s'), ['TypeError', `Cell.duration takes no symbol; ${forms}`]],
    ['a function', () => 1, ['TypeError', `Cell.duration takes no function; ${forms}`]],
    ['a number', 5, ['TypeError', `Cell.duration takes no number, which has no unit; ${forms}`]],
    [
      'undefined',
      undefined,
      ['TypeError', 'the value at "/duration" is undefined; an empty cell is null'],
    ],
    [
      'another key besides milliseconds',
      { milliseconds: 1, seconds: 1 },
      [
        'TypeError',
        `the keys of the object given to Cell.duration are not \`milliseconds\` alone; ${forms}`,
      ],
    ],
    [
      'no key',
      {},
      [
        'TypeError',
        `the keys of the object given to Cell.duration are not \`milliseconds\` alone; ${forms}`,
      ],
    ],
    [
      'milliseconds that is a string',
      { milliseconds: '1' },
      ['TypeError', 'the value at "/duration/milliseconds" is a string; milliseconds is a number'],
    ],
    [
      'milliseconds that is undefined',
      { milliseconds: undefined },
      ['TypeError', 'the value at "/duration/milliseconds" is undefined; milliseconds is a number'],
    ],
    [
      'a class instance',
      new (class Span {
        milliseconds = 1;
      })(),
      ['TypeError', `Cell.duration takes no Span instance; ${forms}`],
    ],
    ['an array', [], ['TypeError', `Cell.duration takes no array; ${forms}`]],
    [
      'NaN',
      { milliseconds: Number.NaN },
      ['RangeError', 'the value at "/duration/milliseconds" is NaN, which JSON has no number for'],
    ],
    [
      'an infinity',
      { milliseconds: 1 / 0 },
      [
        'RangeError',
        'the value at "/duration/milliseconds" is Infinity, which JSON has no number for',
      ],
    ],
    [
      'a negative infinity',
      { milliseconds: -1 / 0 },
      [
        'RangeError',
        'the value at "/duration/milliseconds" is -Infinity, which JSON has no number for',
      ],
    ],
  ])('refuses %s', (_, value, expected) => {
    expect(thrown(() => Cell.duration(value as never))).toEqual(expected);
  });

  const temporal = (globalThis as { Temporal?: { Duration: { from(text: string): unknown } } })
    .Temporal;

  it.skipIf(temporal === undefined)('refuses a Temporal.Duration', () => {
    const span = temporal?.Duration.from('PT1H');
    expect(thrown(() => Cell.duration(span as never))).toEqual([
      'TypeError',
      `Cell.duration takes no Duration instance; ${forms}`,
    ]);
  });

  it('returns what a TaggedCell holds', () => {
    const cell: Readonly<TaggedCell> = Cell.duration('1:00');
    expect(cell.duration).toBe('1:00');
  });
});
