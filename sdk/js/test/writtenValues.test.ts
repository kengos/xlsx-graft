/** The value a session writes is the value that was checked, at each place a caller gives one. */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  CalendarDate,
  CellError,
  TimeOfDay,
  type WriteRow,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { counting, writtenAsOne } from './support/objects.js';
import { output } from './support/session.js';
import { thrown } from './support/thrown.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

/**
 * The lines the sessions of a test sent, without a `create` line that has no
 * option and without the `save` line, which a session the engine stopped does
 * not send.
 */
function ops(): string[] {
  const bare = ['', '{"op":"create"}', '{"op":"save"}'];
  return spy
    .sent()
    .split('\n')
    .filter((line) => !bare.includes(line));
}

/** The lines a session sends for the op that `build` writes. */
function sent(build: (book: WriteSession) => void): string[] {
  writer.create(output(), build);
  return ops();
}

// Each entry: the place, a call that gives `value` there, and the op it writes
// for a value whose JSON is `json`.
type Place = [string, (book: WriteSession, value: never) => void, (json: string) => string];

const PLACES: Place[] = [
  [
    'a value of rawOp',
    (book, value) => book.rawOp({ op: 'x', a: [value] }),
    (json) => `{"op":"x","a":[${json}]}`,
  ],
  [
    'an argument of an op method',
    (book, value) => book.columnWidth('S', 'A', value),
    (json) => `{"op":"columnWidth","sheet":"S","columns":"A","width":${json}}`,
  ],
  [
    'an option of an op method',
    (book, value) => book.style('Bold', { font: value }),
    (json) => `{"op":"style","name":"Bold","font":${json}}`,
  ],
  [
    'the columns of a row method',
    (book, value) => book.rows('S', [], { columns: value }),
    (json) => `{"op":"rows","sheet":"S","columns":${json},"rows":[]}`,
  ],
  [
    'a key of a row',
    (book, value) => book.rows('S', [{ height: value, cells: [1] }]),
    (json) => `{"op":"rows","sheet":"S","rows":[{"height":${json},"cells":[1]}]}`,
  ],
  [
    'a key of a cell of a row',
    (book, value) => book.rows('S', [[{ string: value }]]),
    (json) => `{"op":"rows","sheet":"S","rows":[{"cells":[{"string":${json}}]}]}`,
  ],
  [
    'a key of the cell of `cell`',
    (book, value) => book.cell('S', 'A1', { string: value }),
    (json) => `{"op":"cell","sheet":"S","at":"A1","string":${json}}`,
  ],
];

const HOLDERS: [string, string][] = [
  ['an object', '{"item":"A"}'],
  ['an array', '["A"]'],
  ['an array of a class derived from Array', '["A"]'],
];

/** An object whose key `n` is, each time it is read, how many times it was read. */
function counter(): object {
  let reads = 0;
  return {
    get n(): number {
      reads += 1;
      return reads;
    },
  };
}

describe('a value whose toJSON is hidden or inherited', () => {
  const cases = PLACES.flatMap(([place, give, op]) =>
    HOLDERS.map(([holder, json]) => [holder, place, give, op(json)] as const),
  );

  it.each(cases)('is written as what it holds: %s as %s', (holder, _, give, op) => {
    const value = new Map(writtenAsOne('A')).get(holder);
    expect(sent((book) => give(book, value as never))).toEqual([op]);
  });

  it('is written as what it holds: `default`, and the op of rawOp itself', () => {
    const [, value] = writtenAsOne('A')[0] as [string, never];
    writer.create(output(), { default: value }, (book) => book.rawOp(value));
    expect(ops()).toEqual(['{"op":"create","default":{"item":"A"}}', '{"item":"A"}']);
  });
});

describe('a value that is another one each time it is read', () => {
  it.each(PLACES)('is written as it was first read: %s', (_, give, op) => {
    expect(sent((book) => give(book, counter() as never))).toEqual([op('{"n":1}')]);
  });

  it('is written as it was first read: `default`, and the op of rawOp itself', () => {
    writer.create(output(), { default: counter() }, (book) => book.rawOp(counter() as never));
    expect(ops()).toEqual(['{"op":"create","default":{"n":1}}', '{"n":1}']);
  });

  it('is written as it was first read: a key of a row, of a cell and the text of a CellError', () => {
    const read = (value: object, key: string): never =>
      Object.defineProperty(value, key, {
        enumerable: true,
        get: Object.getOwnPropertyDescriptor(counter(), 'n')?.get as () => number,
      }) as never;
    const error = () => read(Object.create(CellError.prototype), 'text');
    writer.create(output(), (book) => {
      book.rows('S', [read({ cells: [read({}, 'number'), error()] }, 'height')]);
    });
    writer.create(output(), (book) => book.cell('S', 'A1', read({}, 'number')));
    writer.create(output(), (book) => book.cell('S', 'A1', error()));
    expect(ops()).toEqual([
      '{"op":"rows","sheet":"S","rows":[{"cells":[{"number":1},{"error":1}],"height":1}]}',
      '{"op":"cell","sheet":"S","at":"A1","number":1}',
      '{"op":"cell","sheet":"S","at":"A1","error":1}',
    ]);
  });

  it.each<[string, (book: WriteSession, cell: never) => void]>([
    ['a row', (book, cell) => book.rows('S', [[cell]])],
    ['`cell`', (book, cell) => book.cell('S', 'A1', cell)],
  ])('is read once: a key of a cell given to %s', (_, give) => {
    const { object, reads } = counting('number', 1);
    expect(sent((book) => give(book, object as never))).toHaveLength(1);
    expect(reads()).toBe(1);
  });

  it('is read once: the cells of a row', () => {
    const { object, reads } = counting('cells', [1]);
    expect(sent((book) => book.rows('S', [object as WriteRow]))).toEqual([
      '{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}',
    ]);
    expect(reads()).toBe(1);
  });
});

/** A `Date` whose methods give the time as it is in the zone +09:00. */
class Tokyo extends Date {
  override getTime(): number {
    return super.getTime() + 9 * 3_600_000;
  }
  override valueOf(): number {
    return this.getTime();
  }
  override getUTCFullYear(): number {
    return new Date(this.getTime()).getUTCFullYear();
  }
  override toISOString(): string {
    return new Date(this.getTime()).toISOString().replace('Z', '+09:00');
  }
}
const date = new Tokyo('2026-12-15T00:30:05.678Z');

describe('a date of the workbook whose class has methods of its own', () => {
  it('is written in UTC: `created` and `modified`', () => {
    writer.create(output(), { created: date, modified: date }, () => {});
    writer.open(fixture('table.xlsx'), output(), { modified: date }, () => {});
    const utc = '2026-12-15T00:30:05Z';
    expect(spy.sent().split('\n')).toEqual([
      '{"op":"create"}',
      `{"op":"save","properties":{"created":"${utc}","modified":"${utc}"}}`,
      '{"op":"open"}',
      `{"op":"save","properties":{"modified":"${utc}"}}`,
      '',
    ]);
  });

  it('is written, or refused, for its year in UTC', () => {
    const last = new Tokyo('9999-12-31T23:00:00Z');
    writer.create(output(), { created: last }, () => {});
    expect(spy.sent()).toContain('{"created":"9999-12-31T23:00:00Z"}');
    writer.create(output(), { created: new Tokyo('0001-01-01T00:00:00Z') }, () => {});
    expect(spy.sent()).toContain('{"created":"0001-01-01T00:00:00Z"}');
    const before = new Tokyo('0000-12-31T23:00:00Z');
    for (const key of ['created', 'modified']) {
      expect(thrown(() => writer.create(output(), { [key]: before }, () => {}))).toEqual([
        'RangeError',
        `\`${key}\` is an invalid Date or its year is not from 1 to 9999`,
      ]);
    }
  });
});

describe('a Date of a cell whose class has methods of its own', () => {
  const zoned = { timezone: 'Asia/Tokyo' };
  const row = (json: string): string => `{"op":"rows","sheet":"S","rows":[{"cells":[${json}]}]}`;
  const cell = (json: string): string => `{"op":"cell","sheet":"S","at":"A1",${json}}`;

  it.each([
    [{}, '"datetime":"2026-12-15T00:30:05.678"'],
    [zoned, '"datetime":"2026-12-15T09:30:05.678"'],
  ])('is written as the instant it holds, with the options %o', (options, json) => {
    writer.create(output(), options, (book) => book.rows('S', [[date]]));
    writer.create(output(), options, (book) => book.cell('S', 'A1', date));
    expect(ops()).toEqual([row(`{${json}}`), cell(json)]);
  });

  it('is written as the instant it holds, by an async session', async () => {
    async function* rows(): AsyncGenerator<WriteRow> {
      yield [date];
    }
    await writer.createAsync(output(), async (book) => book.rows('S', rows()));
    expect(ops()).toEqual([row('{"datetime":"2026-12-15T00:30:05.678"}')]);
  });

  it('is written, or refused, for its year in the zone', () => {
    const last = new Tokyo('9999-12-31T23:00:00Z');
    expect(sent((book) => book.rows('S', [[last]]))).toEqual([
      row('{"datetime":"9999-12-31T23:00:00.000"}'),
    ]);
    writer.create(output(), zoned, (book) => {
      expect(thrown(() => book.rows('S', [[last]]))).toEqual([
        'RangeError',
        'the value at "/rows/0/cells/0" is a Date whose year in the zone "Asia/Tokyo" is not ' +
          'from 1 to 9999',
      ]);
    });
  });

  it('is written for the year 1, and refused for the year 0', () => {
    const first = new Tokyo('0001-01-01T00:00:00Z');
    const before = new Tokyo('0000-12-31T23:59:59.999Z');
    const json = '"datetime":"0001-01-01T00:00:00.000"';
    expect(sent((book) => book.rows('S', [[first]]))).toEqual([row(`{${json}}`)]);
    writer.create(output(), (book) => {
      expect(thrown(() => book.rows('S', [[before]]))).toEqual([
        'RangeError',
        'the value at "/rows/0/cells/0" is a Date whose year in the zone "UTC" is not ' +
          'from 1 to 9999',
      ]);
    });
  });

  it('is refused when it is invalid, whatever its getTime returns', () => {
    class Zero extends Date {
      override getTime(): number {
        return 0;
      }
    }
    writer.create(output(), (book) => {
      expect(thrown(() => book.rows('S', [[new Zero(Number.NaN)]]))).toEqual([
        'RangeError',
        'the value at "/rows/0/cells/0" is an invalid Date',
      ]);
    });
  });
});

describe('a Date whose own methods all throw', () => {
  const refuse = (): never => {
    throw new Error('a method of the Date was called');
  };
  class Throwing extends Date {}
  const keys = Reflect.ownKeys(Date.prototype).filter((key) => key !== 'constructor');
  for (const key of keys) {
    Object.defineProperty(Throwing.prototype, key, { value: refuse });
  }
  const at = new Throwing('2026-12-15T00:30:05.678Z');

  it('is written as the instant it holds: a cell, `created` and `modified`', () => {
    expect(() => at.getTime()).toThrow('a method of the Date was called');
    writer.create(output(), { created: at, modified: at }, (book) => {
      book.addSheet('S');
      book.rows('S', [[at]]);
      book.cell('S', 'B1', at);
    });
    expect(spy.sent().split('\n').slice(2)).toEqual([
      '{"op":"rows","sheet":"S","rows":[{"cells":[{"datetime":"2026-12-15T00:30:05.678"}]}]}',
      '{"op":"cell","sheet":"S","at":"B1","datetime":"2026-12-15T00:30:05.678"}',
      '{"op":"save","properties":{"created":"2026-12-15T00:30:05Z","modified":"2026-12-15T00:30:05Z"}}',
      '',
    ]);
  });
});

describe('a key `style` that is undefined in an object inside a cell', () => {
  const cell = { x: { style: undefined } } as never;

  it('is left out in a row', () => {
    expect(sent((book) => book.rows('S', [[cell]]))).toEqual([
      '{"op":"rows","sheet":"S","rows":[{"cells":[{"x":{}}]}]}',
    ]);
  });

  it('is refused by `cell`', () => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.cell('S', 'A1', cell))).toEqual([
        'TypeError',
        'the value at "/x/style" is undefined, which is no JSON value',
      ]);
    });
  });
});

describe('the text of a CalendarDate, a TimeOfDay or a CellError', () => {
  const day = new (class extends CalendarDate {
    override toString(): string {
      return '\uD800';
    }
  })(2026, 1, 1);
  const time = new (class extends TimeOfDay {
    override toString(): string {
      return '\uD800';
    }
  })(1, 1, 1, 1);
  const error = new CellError('\uD800');

  it.each<[string, (book: WriteSession) => void, string]>([
    ['a date in a row', (book) => book.rows('S', [[day]]), '/rows/0/cells/0/date'],
    ['a time in a row', (book) => book.rows('S', [[time]]), '/rows/0/cells/0/time'],
    ['a date given to `cell`', (book) => book.cell('S', 'A1', day), '/value/date'],
    ['a time given to `cell`', (book) => book.cell('S', 'A1', time), '/value/time'],
    ['an error in a row', (book) => book.rows('S', [[error]]), '/rows/0/cells/0/error'],
    ['an error given to `cell`', (book) => book.cell('S', 'A1', error), '/value/error'],
  ])('is refused for a lone surrogate: %s', (_, give, pointer) => {
    writer.create(output(), (book) => {
      expect(thrown(() => give(book))).toEqual([
        'RangeError',
        `the value at "${pointer}" is a string with a lone surrogate`,
      ]);
    });
    expect(ops()).toEqual([]);
  });

  it('is read once', () => {
    let reads = 0;
    class Changing extends CalendarDate {
      override toString(): string {
        reads += 1;
        return `2026-01-0${reads}`;
      }
    }
    expect(sent((book) => book.rows('S', [[new Changing(2026, 1, 1)]]))).toEqual([
      '{"op":"rows","sheet":"S","rows":[{"cells":[{"date":"2026-01-01"}]}]}',
    ]);
    expect(reads).toBe(1);
  });
});
