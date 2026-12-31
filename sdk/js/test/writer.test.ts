import { existsSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  type AsyncWriteSession,
  ClosedError,
  Diagnostic,
  LibraryNotFoundError,
  PolicyInvalidError,
  Result,
  type WriteCreateOptions,
  type WriteOpenOptions,
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
  Writer,
  type WriterOptions,
  type WriteSession,
  XlsxGraftError,
  XlsxReader,
} from '../src/index.js';
import { fixture, PACKAGE_ROOT } from './support/engine.js';
import { counting, writtenAsOne } from './support/objects.js';
import {
  REFUSED_POLICY_OPTIONS,
  REFUSED_POLICY_VALUES,
  REFUSED_RULE_VALUES,
} from './support/refusedOptions.js';
import { thrown } from './support/thrown.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const TABLE = fixture('table.xlsx');
const DEC_15 = new Date('2026-12-15T00:00:00Z');

let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
  vi.unstubAllEnvs();
});

function output(): string {
  return join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), 'out.xlsx');
}

function addSheetAndRow(book: WriteSession): void {
  book.rawOp({ op: 'addSheet', name: 'Sheet1' });
  book.rawOp({ op: 'rows', sheet: 'Sheet1', rows: [{ cells: ['a', 1] }] });
}

const nothing = (): void => {};

function rowsOf(path: string, sheet: string): unknown {
  return XlsxReader.open(path, (book) => [...book.sheet(sheet).rows()].map((row) => row.values))
    .value;
}

/** The value expected of a created workbook whose one sheet, `Sheet1`, got one row. */
function oneRow(workbook: Uint8Array | null): WriteOutput {
  const sheet = new WriteOutputSheet('Sheet1', true, 1, 1, null);
  return new WriteOutput(workbook, [sheet], new WriteOutputStylesPart(1, 0), [], null);
}

/** The value expected of `table.xlsx` opened and saved with no op. */
function unchangedTable(workbook: Uint8Array | null): WriteOutput {
  const sheet = new WriteOutputSheet('Data', false, null, null, null);
  return new WriteOutput(workbook, [sheet], new WriteOutputStylesPart(1, 0), [], null);
}

/** The diagnostic for an `addSheet` op with no `name` at `line` of the ops. */
function noName(line: number): Diagnostic {
  return new Diagnostic({
    code: 'op_invalid',
    severity: 'error',
    message: 'the op has no `name`',
    args: { hint: 'name', op: 'addSheet', reason: 'required' },
    location: { line, pointer: '' },
    decidedBy: null,
    fix: null,
  });
}

function thrownBy(call: () => unknown): unknown {
  try {
    call();
  } catch (error) {
    return error;
  }
  throw new Error('nothing was thrown');
}

describe('Writer#create', () => {
  const writer = new Writer();

  it('sends the create line, the ops and the save line, and writes the file', () => {
    const path = output();
    const result = writer.create(path, { created: DEC_15 }, addSheetAndRow);
    expect(result).toStrictEqual(new Result(true, oneRow(null), []));
    expect(spy.chunks).toEqual([
      '{"op":"create"}\n' +
        '{"op":"addSheet","name":"Sheet1"}\n' +
        '{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}\n' +
        '{"op":"save","properties":{"created":"2026-12-15T00:00:00Z"}}\n',
    ]);
    expect(rowsOf(path, 'Sheet1')).toEqual([['a', 1]]);
    expect([spy.made, spy.finished, spy.closed]).toEqual([['path'], 1, 1]);
  });

  it('takes a file: URL, and options that are undefined as none', () => {
    const path = output();
    expect(writer.create(pathToFileURL(path), undefined, addSheetAndRow).success).toBe(true);
    expect(rowsOf(path, 'Sheet1')).toEqual([['a', 1]]);
    expect(spy.sent().startsWith('{"op":"create"}\n')).toBe(true);
    expect(spy.sent().endsWith('{"op":"save"}\n')).toBe(true);
  });

  it('fails with the diagnostic of an op that is not valid, sends no more, and writes no file', () => {
    const path = output();
    const stopped: boolean[] = [];
    const result = writer.create(path, (book) => {
      stopped.push(book.stopped);
      book.rawOp({ op: 'addSheet' });
      stopped.push(book.stopped);
      addSheetAndRow(book);
      stopped.push(book.stopped);
    });
    expect(stopped).toEqual([false, true, true]);
    expect(spy.chunks).toEqual(['{"op":"create"}\n', '{"op":"addSheet"}\n']);
    const stoppedAtTheFirstCall = new WriteOutput(null, [], null, [], new WriteOutputStop(0, null));
    expect(result).toStrictEqual(new Result(false, stoppedAtTheFirstCall, [noName(2)]));
    expect(existsSync(path)).toBe(false);
  });

  it('puts the default, the rules and both dates in the lines, by the engine names', () => {
    const options: WriteCreateOptions = {
      default: { font: { name: '游ゴシック', size: 11 }, rowHeight: 20 },
      created: new Date('1969-12-31T23:59:59.999Z'),
      modified: DEC_15,
      timezone: 'Asia/Tokyo',
      rules: {
        targets: ['excel >= 2016'],
        bestEffort: ['excel 2019'],
        allowFunctions: ['SEQUENCE'],
        allowParts: ['macro'],
        failOn: 'warn',
      },
    };
    writer.createBytes(options, nothing);
    expect(spy.sent()).toBe(
      '{"op":"create","default":{"font":{"name":"游ゴシック","size":11},"rowHeight":20},' +
        '"rules":{"targets":["excel >= 2016"],"bestEffort":["excel 2019"],' +
        '"functions":{"allow":["SEQUENCE"]},"parts":{"allow":["macro"]},"failOn":"warn"}}\n' +
        '{"op":"save","properties":{"created":"1969-12-31T23:59:59Z",' +
        '"modified":"2026-12-15T00:00:00Z"}}\n',
    );
  });

  it('leaves out a null default, date and rules, and rules that hold no rule', () => {
    writer.createBytes({ default: null, created: null, modified: null, rules: null }, nothing);
    writer.createBytes({ default: {}, rules: { targets: null } }, nothing);
    expect(spy.sent()).toBe(
      '{"op":"create"}\n{"op":"save"}\n{"op":"create","default":{}}\n{"op":"save"}\n',
    );
  });

  it('calls no build and fails with the io error of an engine that made no session', () => {
    spy.refused = { status: 3, message: 'the thread could not be started', detail: 'all of it' };
    const build = vi.fn();
    expect(writer.create(output(), build)).toStrictEqual(
      new Result(
        false,
        null,
        [],
        new Diagnostic({
          code: 'io',
          severity: 'error',
          message: 'the thread could not be started',
          detail: 'all of it',
        }),
      ),
    );
    expect(build).not.toHaveBeenCalled();
  });

  it('calls no build and fails with the panic error from an async entry when the engine made no session', async () => {
    spy.refused = { status: 2 };
    const build = vi.fn();
    const result = await writer.createBytesAsync(build);
    expect([result.success, result.value, result.error?.code]).toEqual([false, null, 'panic']);
    expect(build).not.toHaveBeenCalled();
  });

  it('throws an XlsxGraftError when the engine refuses the arguments of the package', () => {
    spy.refused = { status: 4 };
    expect(() => writer.createBytes(nothing)).toThrow(XlsxGraftError);
  });

  it('throws the exception of build itself, closes the session and writes no file', () => {
    const path = output();
    const raised = new Error('boom');
    const thrown = thrownBy(() =>
      writer.create(path, (book) => {
        addSheetAndRow(book);
        throw raised;
      }),
    );
    expect(thrown).toBe(raised);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });

  it('saves when build returns a value that is neither a promise nor a generator, such as an array', () => {
    const path = output();
    const result = writer.create(path, (book) =>
      ['Sheet1', 'Sheet2'].map((name) => book.rawOp({ op: 'addSheet', name })),
    );
    const sheets = [
      new WriteOutputSheet('Sheet1', true, null, null, null),
      new WriteOutputSheet('Sheet2', true, null, null, null),
    ];
    const value = new WriteOutput(null, sheets, new WriteOutputStylesPart(1, 0), [], null);
    expect(result).toStrictEqual(new Result(true, value, []));
    expect([spy.finished, existsSync(path)]).toEqual([1, true]);
  });

  it('throws a TypeError for a build that returns a promise, and leaves no rejection unhandled', async () => {
    const path = output();
    const unhandled = vi.fn();
    process.on('unhandledRejection', unhandled);
    const build = async (): Promise<void> => {
      throw new Error('after the session closed');
    };
    // @ts-expect-error: `create` takes no build that returns a promise.
    const call = () => writer.create(path, build);
    expect(call).toThrow(TypeError);
    expect(call).toThrow(
      '`build` returned a promise: nothing was saved. `create` saves when `build` returns; ' +
        'use `createAsync` for an async `build`',
    );
    await new Promise((resolve) => setTimeout(resolve, 20));
    process.off('unhandledRejection', unhandled);
    expect(unhandled).not.toHaveBeenCalled();
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 2, false]);
  });

  it('names the entry called and its async one in the TypeError for a promise', () => {
    const promised = () => Promise.resolve() as never;
    expect(() => writer.createBytes(promised)).toThrow(
      '`createBytes` saves when `build` returns; use `createBytesAsync`',
    );
    expect(() => writer.open(TABLE, output(), promised)).toThrow('use `openAsync`');
    expect(() => writer.openBytes(readFileSync(TABLE), promised)).toThrow('use `openBytesAsync`');
    expect(spy.finished).toBe(0);
  });

  it('throws a TypeError for a build that returns a generator, whose body is not run', () => {
    const run = vi.fn();
    function* generator(): Generator<number> {
      run();
      yield 1;
    }
    async function* asyncGenerator(): AsyncGenerator<number> {
      run();
      yield 1;
    }
    for (const build of [generator, asyncGenerator]) {
      expect(() => writer.createBytes(build as never)).toThrow(
        '`build` returned a generator, whose body was not run: nothing was saved',
      );
    }
    expect(run).not.toHaveBeenCalled();
    expect([spy.finished, spy.closed]).toEqual([0, 2]);
  });

  it('throws a TypeError for a build that returns an object with a `then` method', () => {
    // biome-ignore lint/suspicious/noThenProperty: a thenable that is no Promise.
    const thenable = { then: () => {} };
    expect(() => writer.createBytes(() => thenable as never)).toThrow(
      '`build` returned a promise: nothing was saved',
    );
    expect([spy.finished, spy.closed]).toEqual([0, 1]);
  });

  it('throws a ClosedError with no cause for a session used after build returned', () => {
    const kept: WriteSession[] = [];
    writer.createBytes((book) => {
      kept.push(book);
    });
    const [book] = kept as [WriteSession];
    for (const use of [() => book.rawOp({ op: 'addSheet' }), () => book.stopped]) {
      const thrown = thrownBy(use) as ClosedError;
      expect(thrown).toBeInstanceOf(ClosedError);
      expect(thrown.message).toBe('the write session has ended');
      expect(thrown.cause).toBeUndefined();
    }
  });
});

describe('Writer#createBytes', () => {
  const writer = new Writer();

  it('returns the workbook in the value', () => {
    const result = writer.createBytes(addSheetAndRow);
    const workbook = result.value?.workbook as Uint8Array;
    expect(Buffer.from(workbook.subarray(0, 2)).toString()).toBe('PK');
    expect(result).toStrictEqual(new Result(true, oneRow(workbook), []));
    expect(spy.made).toEqual(['bytes']);
  });
});

describe('Writer#open and Writer#openBytes', () => {
  const writer = new Writer();

  it('edits a workbook from a path into a file', () => {
    const path = output();
    const result = writer.open(pathToFileURL(TABLE), path, { modified: DEC_15 }, nothing);
    expect(result).toStrictEqual(new Result(true, unchangedTable(null), []));
    expect(spy.chunks).toEqual([
      '{"op":"open"}\n{"op":"save","properties":{"modified":"2026-12-15T00:00:00Z"}}\n',
    ]);
    expect(readFileSync(path).subarray(0, 2).toString()).toBe('PK');
  });

  it('reads only the part of the buffer a Uint8Array view covers, and returns the workbook as bytes', () => {
    const table = readFileSync(TABLE);
    const padded = new Uint8Array(table.length + 10);
    padded.set(table, 4);
    const view = padded.subarray(4, 4 + table.length);
    const result = writer.openBytes(
      view,
      { rules: { allowParts: ['macro'], failOn: 'warn' } },
      nothing,
    );
    const workbook = result.value?.workbook as Uint8Array;
    expect(Buffer.from(workbook.subarray(0, 2)).toString()).toBe('PK');
    expect(result).toStrictEqual(new Result(true, unchangedTable(workbook), []));
    expect(spy.sent()).toBe(
      '{"op":"open","rules":{"parts":{"allow":["macro"]},"failOn":"warn"}}\n{"op":"save"}\n',
    );
  });

  it.each([
    ['data', () => writer.openBytes(new Uint8Array(), nothing)],
    ['path', () => writer.open('', output(), nothing)],
  ])('fails for empty %s with a message that says it is empty', (_, call) => {
    const result = call();
    expect(result.success).toBe(false);
    expect(result.diagnostics.map(({ code, args, message }) => [code, args, message])).toEqual([
      [
        'op_invalid',
        { reason: 'input_missing', op: 'open', hint: '' },
        '`open` edits an input workbook, but none was given, or the path or the data given is empty',
      ],
    ]);
  });

  it('calls build and fails with an io error for an input that cannot be read', () => {
    const path = output();
    const build = vi.fn();
    const result = writer.open('/nowhere/in.xlsx', path, build);
    expect(build).toHaveBeenCalledOnce();
    expect(result).toStrictEqual(
      new Result(
        false,
        new WriteOutput(null, [], null, [], null),
        [],
        new Diagnostic({
          code: 'io',
          severity: 'error',
          message: '/nowhere/in.xlsx could not be opened: No such file or directory (os error 2)',
        }),
      ),
    );
    expect(existsSync(path)).toBe(false);
  });
});

describe('the arguments of an entry', () => {
  const writer = new Writer();
  const build = vi.fn();
  const path = '/nowhere/out.xlsx';

  it.each<[string, unknown, ErrorConstructor, string]>([
    ['options that are not an object', 5, TypeError, '`options` is not an object'],
    ['options that are an array', [], TypeError, '`options` is not an object'],
    [
      'options with a key that is no option',
      { create: 1 },
      TypeError,
      '`options` has no key `create`',
    ],
    [
      'options with a name of a rule',
      { targets: [] },
      TypeError,
      '`options` has no key `targets`: write it under `rules`',
    ],
    ['rules that are not an object', { rules: 'warn' }, TypeError, '`rules` is not an object'],
    [
      'rules with a key that is no rule',
      { rules: { target: [] } },
      TypeError,
      '`rules` has no key `target`',
    ],
    ['a zone Intl does not take', { timezone: 'Nowhere' }, RangeError, 'timezone "Nowhere"'],
    ['a zone that is null', { timezone: null }, TypeError, '`timezone` is null, not a string'],
    ['a date that is a string', { created: '2026-12-15' }, TypeError, '`created` is not a Date'],
    ['a date that is a number', { modified: 0 }, TypeError, '`modified` is not a Date'],
    ['an invalid Date', { modified: new Date(Number.NaN) }, RangeError, '`modified`'],
    [
      'a default that holds a BigInt',
      { default: { rowHeight: 1n } },
      TypeError,
      '/default/rowHeight',
    ],
    [
      'a default with NaN',
      { default: { rowHeight: Number.NaN } },
      RangeError,
      '/default/rowHeight',
    ],
    [
      'a default with a lone surrogate',
      { default: { font: { name: '\uD800' } } },
      RangeError,
      'the value at "/default/font/name" is a string with a lone surrogate',
    ],
    [
      'options that are a Map',
      new Map([['modified', new Date(0)]]),
      TypeError,
      '`options` is a Map instance, not a plain object',
    ],
    [
      'options that inherit an option from another object',
      Object.create({ modified: new Date(0) }),
      TypeError,
      '`options` is an Object instance, not a plain object',
    ],
    [
      'rules that are a Map',
      { rules: new Map([['targets', []]]) },
      TypeError,
      '`rules` is a Map instance, not a plain object',
    ],
  ])('refuses %s before the session is started', (_, options, type, message) => {
    const call = () => writer.create(path, options as WriteCreateOptions, build);
    expect(call).toThrow(type);
    expect(call).toThrow(message);
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });

  it.each(REFUSED_RULE_VALUES)(
    'throws for rules that hold a value JSON does not have, before the session is started: %s',
    (_, rules, type, message) => {
      const call = () => writer.createBytes({ rules } as WriteCreateOptions, build);
      expect(thrown(call)).toEqual([type, message]);
      expect([spy.made, build.mock.calls]).toEqual([[], []]);
    },
  );

  it('refuses a key of the prototype of the options that is no option', () => {
    const options = Object.create({ create: 1 }) as WriteCreateOptions;
    expect(() => writer.create(path, options, build)).toThrow('`options` has no key `create`');
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });

  it.each(['created', 'default'])('refuses `%s` for a workbook that is opened', (key) => {
    const options = { [key]: null } as WriteOpenOptions;
    const call = () => writer.open(TABLE, path, options, build);
    expect(call).toThrow(TypeError);
    expect(call).toThrow(`\`open\` takes no \`${key}\``);
    expect(spy.made).toEqual([]);
  });

  it('tells the caller of openBytes, in the TypeError, to write a rule under `rules`', () => {
    const options = { failOn: 'warn' } as WriteOpenOptions;
    expect(() => writer.openBytes(readFileSync(TABLE), options, build)).toThrow(
      '`options` has no key `failOn`: write it under `rules`',
    );
    expect(spy.made).toEqual([]);
  });

  it('throws for a URL that is not a file: URL and for a path that holds a lone surrogate', () => {
    const web = new URL('https://example.com/out.xlsx');
    expect(() => writer.create(web, build)).toThrow(TypeError);
    expect(() => writer.create('\uD800.xlsx', build)).toThrow(RangeError);
    expect(() => writer.create('\uD800.xlsx', build)).toThrow('`output`');
    expect(() => writer.open('\uD800.xlsx', path, build)).toThrow('`input`');
    expect(() => writer.open(TABLE, '\uD800.xlsx', build)).toThrow('`output`');
    expect(() => writer.open(web, path, build)).toThrow(TypeError);
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });

  it('refuses an input or data that is null, and does not create a workbook', () => {
    expect(() => writer.open(null as never, path, build)).toThrow(TypeError);
    expect(() => writer.openBytes(null as never, build)).toThrow('`data` is not a Uint8Array');
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });

  it('reports the options, then the zone, then the path or the data, then the values of the options', () => {
    const web = new URL('https://example.com/out.xlsx');
    const values = { rules: { targets: [1n] }, default: { rowHeight: 1n } } as never;
    const rules = { rules: { targets: [1n] } } as never;
    const zone = { timezone: 'Nowhere', rules: { targets: [1n] } } as never;
    expect(() => writer.create(web, { ...(zone as object), key: 1 } as never, build)).toThrow(
      '`options` has no key `key`',
    );
    expect(() => writer.create(web, zone, build)).toThrow('timezone "Nowhere"');
    expect(() => writer.openBytes(null as never, zone, build)).toThrow('timezone "Nowhere"');
    expect(() => writer.create(web, values, build)).toThrow('must be of scheme file');
    expect(() => writer.create('\uD800.xlsx', values, build)).toThrow('`output`');
    expect(() => writer.open(web, path, rules, build)).toThrow('must be of scheme file');
    expect(() => writer.open(TABLE, web, rules, build)).toThrow('must be of scheme file');
    expect(() => writer.openBytes(null as never, rules, build)).toThrow(
      '`data` is not a Uint8Array',
    );
    expect(() => writer.create(path, values, build)).toThrow('/default/rowHeight');
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });

  it('refuses data that is not bytes, and a build that is not a function', () => {
    expect(() => writer.openBytes('PK' as never, build)).toThrow('`data` is not a Uint8Array');
    for (const call of [
      () => writer.create(path, {} as never),
      () => writer.createBytes(undefined as never),
    ]) {
      expect(call).toThrow(TypeError);
      expect(call).toThrow('`build` is not a function');
    }
    expect([spy.made, build.mock.calls]).toEqual([[], []]);
  });
});

describe('the async entries', () => {
  const writer = new Writer();

  it('wait for build, then save: createAsync, createBytesAsync, openAsync, openBytesAsync', async () => {
    const path = output();
    const build = async (book: AsyncWriteSession): Promise<void> => {
      await Promise.resolve();
      addSheetAndRow(book);
    };
    const created = await writer.createAsync(path, build);
    expect(created).toStrictEqual(new Result(true, oneRow(null), []));
    expect(rowsOf(path, 'Sheet1')).toEqual([['a', 1]]);
    const bytes = await writer.createBytesAsync({ created: DEC_15 }, build);
    const madeBytes = bytes.value?.workbook as Uint8Array;
    expect(bytes).toStrictEqual(new Result(true, oneRow(madeBytes), []));
    const second = output();
    const nothingAsync = async (): Promise<void> => {};
    const opened = await writer.openAsync(TABLE, second, {}, nothingAsync);
    expect(opened).toStrictEqual(new Result(true, unchangedTable(null), []));
    const inMemory = await writer.openBytesAsync(readFileSync(TABLE), nothingAsync);
    const openedBytes = inMemory.value?.workbook as Uint8Array;
    expect(inMemory).toStrictEqual(new Result(true, unchangedTable(openedBytes), []));
    expect([spy.made, spy.finished, spy.closed]).toEqual([
      ['path', 'bytes', 'path', 'bytes'],
      4,
      4,
    ]);
  });

  it('wait for a build that returns an object with a `then` method that is no Promise', async () => {
    const result = await writer.createBytesAsync((book) => {
      const thenable = {
        // biome-ignore lint/suspicious/noThenProperty: a thenable that is no Promise.
        then(resolve: () => void) {
          setTimeout(() => {
            addSheetAndRow(book);
            resolve();
          }, 1);
        },
      };
      return thenable as PromiseLike<void>;
    });
    const workbook = result.value?.workbook as Uint8Array;
    expect(result).toStrictEqual(new Result(true, oneRow(workbook), []));
    expect(spy.sent()).toBe(
      '{"op":"create"}\n' +
        '{"op":"addSheet","name":"Sheet1"}\n' +
        '{"op":"rows","sheet":"Sheet1","rows":[{"cells":["a",1]}]}\n' +
        '{"op":"save"}\n',
    );
  });

  it('reject, and never throw, for a wrong argument, an exception of build and a rejected promise of build', async () => {
    const raised = new Error('boom');
    const build = async (): Promise<void> => {};
    const calls: [() => Promise<unknown>, ErrorConstructor, string][] = [
      [
        () => writer.createAsync(new URL('https://example.com/a.xlsx'), build),
        TypeError,
        'must be of scheme file',
      ],
      [
        () => writer.createBytesAsync({ unknown: 1 } as never, build),
        TypeError,
        '`options` has no key `unknown`',
      ],
      [() => writer.openAsync(TABLE, '\uD800', build), RangeError, '`output`'],
      [
        () => writer.openAsync(null as never, output(), build),
        TypeError,
        '`input` is null, not a string',
      ],
      [() => writer.openBytesAsync(null as never, build), TypeError, '`data` is not a Uint8Array'],
      [() => writer.openBytesAsync('PK' as never, build), TypeError, '`data` is not a Uint8Array'],
      [() => writer.createBytesAsync(5 as never), TypeError, '`build` is not a function'],
    ];
    for (const [call, type, message] of calls) {
      const promise = call();
      await expect(promise).rejects.toThrow(type);
      await expect(promise).rejects.toThrow(message);
    }
    expect(spy.made).toEqual([]);
    const thrownSynchronously = writer.createBytesAsync(() => {
      throw raised;
    });
    await expect(thrownSynchronously).rejects.toBe(raised);
    await expect(writer.createBytesAsync(() => Promise.reject(raised))).rejects.toBe(raised);
    expect([spy.finished, spy.closed]).toEqual([0, 2]);
  });

  it('reject with a TypeError for a build that returns no promise, and save nothing', async () => {
    const path = output();
    // @ts-expect-error: the build of an async entry returns a promise.
    await expect(writer.createAsync(path, addSheetAndRow)).rejects.toThrow(
      '`build` returned no promise: nothing was saved. `createAsync` saves when the promise ' +
        '`build` returns is fulfilled; use `create` for a synchronous `build`',
    );
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });

  it('do not settle while the promise of build does not', async () => {
    const settled = vi.fn();
    writer.createBytesAsync(() => new Promise<void>(() => {})).then(settled, settled);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(settled).not.toHaveBeenCalled();
    expect([spy.finished, spy.closed]).toEqual([0, 0]);
  });

  it('close the session when the promise of build is fulfilled', async () => {
    const kept: AsyncWriteSession[] = [];
    await writer.createBytesAsync(async (book) => {
      kept.push(book);
    });
    const [book] = kept as [AsyncWriteSession];
    expect(() => book.rawOp({})).toThrow(ClosedError);
    expect(() => book.stopped).toThrow(ClosedError);
  });
});

describe('a session interrupted while it sends', () => {
  const writer = new Writer();
  const overflow = new RangeError('Maximum call stack size exceeded');

  /** Catches what `stopped` throws, then checks what the session does after. */
  function swallow(book: WriteSession): void {
    book.rawOp({ op: 'addSheet', name: 'Sheet1' });
    expect(thrownBy(() => book.stopped)).toBe(overflow);
    const after = thrownBy(() => book.rawOp({ op: 'addSheet', name: 'Sheet2' })) as ClosedError;
    expect([after.constructor, after.cause]).toEqual([ClosedError, overflow]);
    expect(book.stopped).toBe(true);
  }

  const onlyOnce = '{"op":"create"}\n{"op":"addSheet","name":"Sheet1"}\n';

  it('throws the exception itself when build does not catch it', () => {
    spy.thrownAfterSend = overflow;
    const path = output();
    const thrown = thrownBy(() =>
      writer.create(path, (book) => {
        book.stopped;
      }),
    );
    expect(thrown).toBe(overflow);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });

  it('throws a ClosedError with the cause when build catches the exception and returns', () => {
    spy.thrownAfterSend = overflow;
    const path = output();
    const thrown = thrownBy(() => writer.create(path, swallow)) as ClosedError;
    expect([thrown.constructor, thrown.cause]).toEqual([ClosedError, overflow]);
    expect(spy.chunks).toEqual([onlyOnce]);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });

  it('rejects with the same kind of ClosedError for an async entry', async () => {
    spy.thrownAfterSend = overflow;
    const path = output();
    const promise = writer.createAsync(path, async (book) => swallow(book));
    await expect(promise).rejects.toMatchObject({ name: 'ClosedError', cause: overflow });
    expect(spy.chunks).toEqual([onlyOnce]);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });
});

describe('new Writer', () => {
  it.each(REFUSED_POLICY_OPTIONS)(
    'throws a TypeError for %s, before it looks for the addon',
    (_, options, message) => {
      vi.stubEnv('XLSX_GRAFT_ADDON', '');
      const call = () => new Writer(options as WriterOptions);
      expect(thrown(call)).toEqual(['TypeError', message]);
    },
  );

  it.each(REFUSED_POLICY_VALUES)(
    'throws for a policy that holds a value JSON does not have, before it looks for the addon: %s',
    (_, options, type, message) => {
      vi.stubEnv('XLSX_GRAFT_ADDON', '');
      const call = () => new Writer(options as WriterOptions);
      expect(thrown(call)).toEqual([type, message]);
    },
  );

  it('reads a value of the policy and of the rules once', () => {
    const policy = counting('maxEntries', 1000);
    const rules = counting('allowFunctions', ['SEQUENCE']);
    const writer = new Writer({ policy: policy.object as Record<string, unknown> });
    writer.createBytes({ rules: rules.object }, nothing);
    expect(spy.sent()).toBe(
      '{"op":"create","rules":{"functions":{"allow":["SEQUENCE"]}}}\n{"op":"save"}\n',
    );
    expect([policy.reads(), rules.reads()]).toEqual([1, 1]);
  });

  it.each(writtenAsOne(1))(
    'gives the engine what a policy value that is %s holds, not what its toJSON returns',
    (_, maxEntries) => {
      const thrown = thrownBy(() => new Writer({ policy: { maxEntries } }));
      expect(thrown).toBeInstanceOf(PolicyInvalidError);
      const { diagnostics } = thrown as PolicyInvalidError;
      expect(diagnostics.map((d) => [d.code, d.args.key])).toEqual([
        ['policy_invalid', 'maxEntries'],
      ]);
    },
  );

  it('is frozen, and takes a null policy', () => {
    const writer = new Writer({ policy: null });
    expect(Object.isFrozen(writer)).toBe(true);
    const result = writer.createBytes((book) => book.rawOp({ op: 'addSheet', name: 'Sheet1' }));
    expect(result.success).toBe(true);
  });

  it('gives the policy to each session', () => {
    const result = new Writer({ policy: { maxOpsLineBytes: 32 } }).createBytes((book) => {
      book.rawOp({ op: 'addSheet', name: 'a sheet with a long name' });
    });
    expect([result.success, result.diagnostics.map((d) => [d.code, d.location.line])]).toEqual([
      false,
      [['op_invalid', 2]],
    ]);
  });

  it('throws a PolicyInvalidError for a policy the engine does not take', () => {
    const thrown = thrownBy(() => new Writer({ policy: { maxOpsLineBytes: 0 } }));
    expect(thrown).toBeInstanceOf(PolicyInvalidError);
    expect((thrown as PolicyInvalidError).diagnostics).toEqual([
      new Diagnostic({
        code: 'policy_invalid',
        severity: 'error',
        message: 'the policy `maxOpsLineBytes` is out of range; it must be 1 to 1073741824',
        args: { hint: '1 to 1073741824', key: 'maxOpsLineBytes', reason: 'out_of_range' },
      }),
    ]);
  });

  it('does not refuse a large policy or large rules itself: the engine reports them', () => {
    const functions = ['A'.repeat(1 << 20)];
    const policy = { forbid: { functions } };
    const thrown = thrownBy(() => new Writer({ policy })) as PolicyInvalidError;
    expect(thrown.diagnostics).toEqual([
      new Diagnostic({
        code: 'policy_invalid',
        severity: 'error',
        message: 'the policy is larger than the 1048576 bytes it may take',
        args: { hint: '1048576', key: '', reason: 'too_large' },
      }),
    ]);
    const result = new Writer().createBytes({ rules: { allowFunctions: functions } }, nothing);
    expect(result).toStrictEqual(
      new Result(false, new WriteOutput(null, [], null, [], null), [
        new Diagnostic({
          code: 'op_invalid',
          severity: 'error',
          message: 'the line is longer than the 1048576 bytes an op may take',
          args: { hint: '1048576', op: '', reason: 'too_large' },
          location: { line: 1 },
        }),
      ]),
    );
  });

  it('throws a LibraryNotFoundError for an addon with no write sessions', () => {
    vi.stubEnv('XLSX_GRAFT_ADDON', join(PACKAGE_ROOT, 'test', 'fixtures', 'version-only.cjs'));
    expect(() => new Writer()).toThrow(LibraryNotFoundError);
    expect(() => new Writer()).toThrow(
      'version-only.cjs exports no `Write.path`, `Write.bytes`, or `checkPolicy`; ',
    );
  });
});
