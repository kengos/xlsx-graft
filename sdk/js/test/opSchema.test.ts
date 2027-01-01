/**
 * The types and the methods of a write session against the JSON Schema of the
 * ops, so that a value of a union, or a key of an op or of an object inside an
 * option, that the engine gains or loses fails a test. (The keys of a tagged
 * cell and of a row object are not compared here.) The unions and the keys of
 * the objects are checked twice: `satisfies` fails the type check when an
 * object below does not have what the type has, and the test when the type does
 * not have what the Schema has.
 */

import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { HYPERLINK_KEYS } from '../src/hyperlinkOptions.js';
import {
  type HyperlinkOptions,
  type ProtectOptions,
  type StyleFormat,
  type TableOptions,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { PROTECT_KEYS } from '../src/protectOptions.js';
import { STYLE_KEYS } from '../src/styleFormat.js';
import { TABLE_KEYS } from '../src/tableOptions.js';
import { WriteSession as Session } from '../src/writeSession.js';
import { opSchema } from './support/engine.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

interface Def {
  enum?: string[];
  properties: Record<string, Def>;
  items: Def;
}

const schema = JSON.parse(readFileSync(opSchema(), 'utf8')) as {
  properties: { op: { enum: string[] } };
  $defs: Record<string, Def>;
};

type Group<K extends keyof StyleFormat> = NonNullable<StyleFormat[K]>;
type Edge = NonNullable<Group<'border'>['left']>;
type ThemeColor = Exclude<Edge['color'], string | undefined>;
type State = Parameters<WriteSession['setSheetState']>[1];
type Column = NonNullable<NonNullable<Parameters<WriteSession['rows']>[2]>['columns']>[number];
type Allow = NonNullable<ProtectOptions['allow']>;
type Target = NonNullable<HyperlinkOptions['target']>;
type Union<T> = Record<Extract<T, string>, true>;

/**
 * The ops of the Schema that have no method yet: a caller sends them with
 * `rawOp`. An op here that is given a method fails a test, so it is taken out.
 */
const WITHOUT_METHOD: readonly string[] = [];

const sorted = (values: readonly string[]): string[] => [...values].sort();
const def = (name: string): Def => schema.$defs[name] as Def;
const keysOf = (name: string): string[] => sorted(Object.keys(def(name).properties));
const valuesOf = (name: string, key: string): string[] =>
  sorted(def(name).properties[key]?.enum as string[]);

describe('the unions of the types', () => {
  it.each<[string, object, string, string]>([
    [
      'underline',
      {
        none: true,
        single: true,
        double: true,
        singleAccounting: true,
        doubleAccounting: true,
      } satisfies Union<Group<'font'>['underline']>,
      'font',
      'underline',
    ],
    [
      'verticalAlign',
      { baseline: true, superscript: true, subscript: true } satisfies Union<
        Group<'font'>['verticalAlign']
      >,
      'font',
      'verticalAlign',
    ],
    [
      'pattern',
      {
        none: true,
        solid: true,
        mediumGray: true,
        darkGray: true,
        lightGray: true,
        darkHorizontal: true,
        darkVertical: true,
        darkDown: true,
        darkUp: true,
        darkGrid: true,
        darkTrellis: true,
        lightHorizontal: true,
        lightVertical: true,
        lightDown: true,
        lightUp: true,
        lightGrid: true,
        lightTrellis: true,
        gray125: true,
        gray0625: true,
      } satisfies Union<Group<'fill'>['pattern']>,
      'fill',
      'pattern',
    ],
    [
      'the style of a border',
      {
        none: true,
        thin: true,
        medium: true,
        dashed: true,
        dotted: true,
        thick: true,
        double: true,
        hair: true,
        mediumDashed: true,
        dashDot: true,
        mediumDashDot: true,
        dashDotDot: true,
        mediumDashDotDot: true,
        slantDashDot: true,
      } satisfies Union<Edge['style']>,
      'borderEdge',
      'style',
    ],
    [
      'horizontal',
      {
        general: true,
        left: true,
        center: true,
        right: true,
        fill: true,
        justify: true,
        centerContinuous: true,
        distributed: true,
      } satisfies Union<Group<'alignment'>['horizontal']>,
      'alignment',
      'horizontal',
    ],
    [
      'vertical',
      { top: true, center: true, bottom: true, justify: true, distributed: true } satisfies Union<
        Group<'alignment'>['vertical']
      >,
      'alignment',
      'vertical',
    ],
    [
      'the state of a sheet',
      { visible: true, hidden: true, veryHidden: true } satisfies Union<State>,
      'setSheetStateOp',
      'state',
    ],
    [
      'the type of a column',
      {
        auto: true,
        string: true,
        number: true,
        bool: true,
        date: true,
        time: true,
        datetime: true,
        duration: true,
      } satisfies Union<Column['type']>,
      'column',
      'type',
    ],
  ])('%s has the values of the Schema', (_, values, name, key) => {
    expect(sorted(Object.keys(values))).toEqual(valuesOf(name, key));
  });
});

describe('the keys of the types', () => {
  it.each<[string, object]>([
    [
      'font',
      {
        name: true,
        size: true,
        bold: true,
        italic: true,
        strike: true,
        underline: true,
        color: true,
        verticalAlign: true,
      } satisfies Record<keyof Group<'font'>, true>,
    ],
    [
      'fill',
      { pattern: true, foreground: true, background: true } satisfies Record<
        keyof Group<'fill'>,
        true
      >,
    ],
    [
      'border',
      {
        left: true,
        right: true,
        top: true,
        bottom: true,
        diagonal: true,
        diagonalUp: true,
        diagonalDown: true,
      } satisfies Record<keyof Group<'border'>, true>,
    ],
    ['borderEdge', { style: true, color: true } satisfies Record<keyof Edge, true>],
    ['themeColor', { theme: true, tint: true } satisfies Record<keyof ThemeColor, true>],
    [
      'alignment',
      {
        horizontal: true,
        vertical: true,
        wrapText: true,
        shrinkToFit: true,
        indent: true,
        textRotation: true,
      } satisfies Record<keyof Group<'alignment'>, true>,
    ],
    [
      'styleProtection',
      { locked: true, hidden: true } satisfies Record<keyof Group<'protection'>, true>,
    ],
    ['column', { type: true, style: true } satisfies Record<keyof Column, true>],
    [
      'allow',
      {
        selectLockedCells: true,
        selectUnlockedCells: true,
        formatCells: true,
        formatColumns: true,
        formatRows: true,
        insertColumns: true,
        insertRows: true,
        insertHyperlinks: true,
        deleteColumns: true,
        deleteRows: true,
        sort: true,
        autoFilter: true,
        pivotTables: true,
        editObjects: true,
        editScenarios: true,
      } satisfies Record<keyof Allow, true>,
    ],
  ])('of %s are those of the Schema', (name, keys) => {
    expect(sorted(Object.keys(keys))).toEqual(keysOf(name));
  });

  it('of StyleFormat are those of the `style` op', () => {
    const keys = {
      font: true,
      fill: true,
      border: true,
      numberFormat: true,
      alignment: true,
      protection: true,
    } satisfies Record<keyof StyleFormat, true>;
    const expected = keysOf('styleOp').filter((key) => !['op', 'name'].includes(key));
    expect([sorted(Object.keys(keys)), sorted(STYLE_KEYS)]).toEqual([expected, expected]);
  });

  it('of ProtectOptions are those of the `protectSheet` op', () => {
    const keys = {
      password: true,
      salt: true,
      spinCount: true,
      allow: true,
    } satisfies Record<keyof ProtectOptions, true>;
    const expected = keysOf('protectSheetOp').filter((key) => !['op', 'sheet'].includes(key));
    expect([sorted(Object.keys(keys)), sorted(PROTECT_KEYS)]).toEqual([expected, expected]);
  });

  it('of TableOptions are those of the `addTable` op', () => {
    const keys = {
      lastRow: true,
      tableStyle: true,
      filterButtons: true,
    } satisfies Record<keyof TableOptions, true>;
    const required = ['op', 'sheet', 'name', 'at', 'columns'];
    const expected = keysOf('addTableOp').filter((key) => !required.includes(key));
    expect([sorted(Object.keys(keys)), sorted(TABLE_KEYS)]).toEqual([expected, expected]);
  });

  it('of HyperlinkOptions are those of the `hyperlink` op', () => {
    const keys = {
      url: true,
      target: true,
      definedName: true,
      tooltip: true,
    } satisfies Record<keyof HyperlinkOptions, true>;
    const expected = keysOf('hyperlinkOp').filter((key) => !['op', 'sheet', 'range'].includes(key));
    expect([sorted(Object.keys(keys)), sorted(HYPERLINK_KEYS)]).toEqual([expected, expected]);
  });

  it('of the target of a link are those of the `hyperlink` op', () => {
    const keys = { sheet: true, range: true } satisfies Record<keyof Target, true>;
    const target = def('hyperlinkOp').properties.target as Def;
    expect(sorted(Object.keys(keys))).toEqual(sorted(Object.keys(target.properties)));
  });

  it('include `pattern` of a fill and `style` of a border edge as required keys', () => {
    // Never called: the calls exist for the type check alone.
    const mistakes = (book: WriteSession): void => {
      // @ts-expect-error: a fill has a pattern.
      book.style('a', { fill: {} });
      // @ts-expect-error: an edge of a border has a style.
      book.style('a', { border: { left: {} } });
    };
    expect(typeof mistakes).toBe('function');
  });
});

describe('the methods of a write session', () => {
  it('include one named after each op the writer does not send itself', () => {
    const ops = schema.properties.op.enum.filter((op) => !['create', 'open', 'save'].includes(op));
    const without = ops.filter((op) => !(op in Session.prototype));
    expect(ops).toHaveLength(24);
    expect(without).toEqual(WITHOUT_METHOD);
  });
});

describe('the line a method sends', () => {
  let spy: Spy;

  beforeEach(() => {
    spy = spyOnWrite();
  });

  afterEach(() => {
    spy.restore();
  });

  // Each method with its required arguments and every optional key. The engine
  // may refuse a call, after the line was sent: each call has its own session.
  const calls: [string, (book: WriteSession) => void][] = [
    ['addSheet', (book) => book.addSheet('S', { position: 1 })],
    ['renameSheet', (book) => book.renameSheet('S', 'T')],
    ['deleteSheet', (book) => book.deleteSheet('S')],
    ['moveSheet', (book) => book.moveSheet('S', 1)],
    ['setSheetState', (book) => book.setSheetState('S', 'hidden')],
    ['activateSheet', (book) => book.activateSheet('S')],
    ['setDefinedName', (book) => book.setDefinedName('N', 'A1', { scope: 'S' })],
    ['removeDefinedName', (book) => book.removeDefinedName('N', { scope: 'S' })],
    [
      'style',
      (book) =>
        book.style('Head', {
          font: {},
          fill: { pattern: 'none' },
          border: {},
          numberFormat: '0',
          alignment: {},
          protection: {},
        }),
    ],
    ['rows', (book) => book.rows('S', [], { columns: [] })],
    ['appendRows', (book) => book.appendRows('S', [], { columns: [] })],
    ['replaceRows', (book) => book.replaceRows('S', [], { columns: [] })],
    ['cell', (book) => book.cell('S', 'A1', 1, { style: 'Head', replaceFormat: true })],
    ['merge', (book) => book.merge('S', 'A1:B1', { clearValues: true })],
    ['unmerge', (book) => book.unmerge('S', 'A1:B1')],
    ['columnWidth', (book) => book.columnWidth('S', 'A', 1)],
    ['rowHeight', (book) => book.rowHeight('S', 1, 1)],
    ['freezePanes', (book) => book.freezePanes('S', { rows: 1, columns: 1 })],
    [
      'protectSheet',
      (book) =>
        book.protectSheet('S', {
          password: 'p',
          salt: 'AAAAAAAAAAAAAAAAAAAAAA==',
          spinCount: 1,
          allow: {},
        }),
    ],
    ['unprotectSheet', (book) => book.unprotectSheet('S')],
    [
      'addTable',
      (book) =>
        book.addTable('S', 'T', 'A1', ['a'], {
          lastRow: 2,
          tableStyle: 'none',
          filterButtons: true,
        }),
    ],
    ['autoFilter', (book) => book.autoFilter('S', 'A1:B2')],
    [
      'hyperlink',
      (book) =>
        book.hyperlink('S', 'A1', {
          url: 'https://example.com/',
          target: { sheet: 'S' },
          definedName: 'N',
          tooltip: 't',
        }),
    ],
    ['note', (book) => book.note('S', 'A1', 'a', { author: 'Kim' })],
  ];

  // The keys of a `cell` op that say what the cell holds are those of a tagged
  // cell, which the Schema does not list among the properties of the op.
  const holding = ['value', 'style'];

  it.each(calls)('of %s has the keys of the op in the Schema', (op, call) => {
    new Writer().createBytes(call);
    const sent = JSON.parse(spy.sent().split('\n')[1] as string) as Record<string, unknown>;
    const keys = Object.keys(sent).filter((key) => op !== 'cell' || !holding.includes(key));
    const name = ['appendRows', 'replaceRows'].includes(op) ? 'rows' : op;
    expect([sent.op, sorted(keys)]).toEqual([op, keysOf(`${name}Op`)]);
  });

  it('is checked for every op that has a method', () => {
    const others = ['create', 'open', 'save', ...WITHOUT_METHOD];
    const ops = schema.properties.op.enum.filter((op) => !others.includes(op));
    expect(sorted(calls.map(([op]) => op))).toEqual(sorted(ops));
  });
});
