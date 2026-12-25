/**
 * The methods of a write session for the sheets, the defined names and the
 * styles of a workbook, from `Writer` over the real engine: the lines sent and
 * the result.
 */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  Diagnostic,
  WriteOutputSheet,
  WriteOutputStop,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { failed, lines, output, saved } from './support/session.js';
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

const added = (name: string) => new WriteOutputSheet(name, true, null, null, null);

describe('the methods for the sheets and the defined names', () => {
  it('send one line each, with the optional keys that are given', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('A');
      book.addSheet('B', { position: 1 });
      book.addSheet('C', { position: null });
      book.addSheet('D', { position: undefined });
      book.addSheet('E', undefined);
      book.addSheet('F', {});
      book.renameSheet('A', 'Data');
      book.moveSheet('Data', 1);
      book.setSheetState('B', 'hidden');
      book.activateSheet('Data');
      book.deleteSheet('C');
      book.setDefinedName('Total', 'Data!$A$1');
      book.setDefinedName('Local', 'Data!$A$2', { scope: 'Data' });
      book.setDefinedName('Rate', 'Data!$A$3', { scope: null });
      book.removeDefinedName('Total');
      book.removeDefinedName('Local', { scope: 'Data' });
      book.removeDefinedName('Rate', { scope: undefined });
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        '{"op":"addSheet","name":"A"}',
        '{"op":"addSheet","name":"B","position":1}',
        '{"op":"addSheet","name":"C"}',
        '{"op":"addSheet","name":"D"}',
        '{"op":"addSheet","name":"E"}',
        '{"op":"addSheet","name":"F"}',
        '{"op":"renameSheet","sheet":"A","name":"Data"}',
        '{"op":"moveSheet","sheet":"Data","position":1}',
        '{"op":"setSheetState","sheet":"B","state":"hidden"}',
        '{"op":"activateSheet","sheet":"Data"}',
        '{"op":"deleteSheet","sheet":"C"}',
        '{"op":"setDefinedName","name":"Total","formula":"Data!$A$1"}',
        '{"op":"setDefinedName","name":"Local","formula":"Data!$A$2","scope":"Data"}',
        '{"op":"setDefinedName","name":"Rate","formula":"Data!$A$3"}',
        '{"op":"removeDefinedName","name":"Total"}',
        '{"op":"removeDefinedName","name":"Local","scope":"Data"}',
        '{"op":"removeDefinedName","name":"Rate"}',
      ),
    );
    expect(result).toStrictEqual(saved(['Data', 'B', 'D', 'E', 'F'].map(added)));
  });
});

describe('style', () => {
  it('sends the groups of the format with their keys unchanged', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('A');
      book.style('Empty');
      book.style('Undefined', undefined);
      book.style('Full', {
        font: {
          name: 'Calibri',
          size: 12,
          bold: true,
          italic: false,
          strike: false,
          underline: 'single',
          color: { theme: 1, tint: 0.5 },
          verticalAlign: 'baseline',
        },
        fill: { pattern: 'solid', foreground: '#FFFF00', background: undefined },
        border: { left: { style: 'thin', color: '#000000' }, diagonalUp: false },
        numberFormat: '#,##0',
        alignment: { horizontal: 'center', vertical: 'top', wrapText: true, indent: 1 },
        protection: { locked: true, hidden: false },
      });
      book.style('Left', { font: null, numberFormat: undefined, fill: { pattern: 'none' } });
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        '{"op":"addSheet","name":"A"}',
        '{"op":"style","name":"Empty"}',
        '{"op":"style","name":"Undefined"}',
        '{"op":"style","name":"Full","font":{"name":"Calibri","size":12,"bold":true,' +
          '"italic":false,"strike":false,"underline":"single","color":{"theme":1,"tint":0.5},' +
          '"verticalAlign":"baseline"},"fill":{"pattern":"solid","foreground":"#FFFF00"},' +
          '"border":{"left":{"style":"thin","color":"#000000"},"diagonalUp":false},' +
          '"numberFormat":"#,##0","alignment":{"horizontal":"center","vertical":"top",' +
          '"wrapText":true,"indent":1},"protection":{"locked":true,"hidden":false}}',
        '{"op":"style","name":"Left","fill":{"pattern":"none"}}',
      ),
    );
    expect(result).toStrictEqual(saved([added('A')]));
  });

  it('sends a snake_case key inside `font` unchanged, which the engine refuses', () => {
    const result = writer.create(output(), (book) => {
      book.style('Head', { font: { vertical_align: 'baseline' } as never });
    });
    expect(spy.sent()).toBe(
      '{"op":"create"}\n' +
        '{"op":"style","name":"Head","font":{"vertical_align":"baseline"}}\n' +
        '{"op":"save"}\n',
    );
    const unknown = new Diagnostic({
      code: 'op_invalid',
      severity: 'error',
      message: 'the op has a key it does not take; did you mean `verticalAlign`?',
      args: { reason: 'unknown_key', op: 'style', hint: 'verticalAlign' },
      location: { line: 2, pointer: '/font/vertical_align' },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([unknown], new WriteOutputStop(0, null)));
  });
});

describe('the arguments of the methods for the workbook', () => {
  it('send a required key that is null as null, which the engine refuses', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet(null as never);
    });
    expect(spy.sent()).toBe('{"op":"create"}\n{"op":"addSheet","name":null}\n{"op":"save"}\n');
    const wrong = new Diagnostic({
      code: 'op_invalid',
      severity: 'error',
      message: 'the op has a value that is not a string',
      args: { reason: 'wrong_type', op: 'addSheet', hint: 'a string' },
      location: { line: 2, pointer: '/name' },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([wrong], new WriteOutputStop(0, null)));
  });

  const missing = undefined as never;
  const undefinedAt = (key: string): [string, string] => [
    'TypeError',
    `the value at "/${key}" is undefined, which is no JSON value`,
  ];

  it.each<[string, (book: WriteSession) => void, string]>([
    ['addSheet with no name', (book) => book.addSheet(missing), 'name'],
    ['renameSheet with no sheet', (book) => book.renameSheet(missing, 'B'), 'sheet'],
    ['renameSheet with no name', (book) => book.renameSheet('A', missing), 'name'],
    ['deleteSheet with no sheet', (book) => book.deleteSheet(missing), 'sheet'],
    ['moveSheet with no sheet', (book) => book.moveSheet(missing, 1), 'sheet'],
    ['moveSheet with no position', (book) => book.moveSheet('A', missing), 'position'],
    ['setSheetState with no sheet', (book) => book.setSheetState(missing, 'hidden'), 'sheet'],
    ['setSheetState with no state', (book) => book.setSheetState('A', missing), 'state'],
    ['activateSheet with no sheet', (book) => book.activateSheet(missing), 'sheet'],
    ['setDefinedName with no name', (book) => book.setDefinedName(missing, 'A1'), 'name'],
    ['setDefinedName with no formula', (book) => book.setDefinedName('N', missing), 'formula'],
    ['removeDefinedName with no name', (book) => book.removeDefinedName(missing), 'name'],
    ['style with no name', (book) => book.style(missing), 'name'],
  ])('throw a TypeError for %s', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(undefinedAt(key));
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it.each<[string, (book: WriteSession) => void, string]>([
    ['addSheet', (book) => book.addSheet('A', { positon: 1 } as never), 'positon'],
    ['setDefinedName', (book) => book.setDefinedName('N', 'A1', { sheet: 'A' } as never), 'sheet'],
    ['removeDefinedName', (book) => book.removeDefinedName('N', { name: 'M' } as never), 'name'],
    ['style', (book) => book.style('S', { number_format: '0' } as never), 'number_format'],
  ])('throw a TypeError for an option that %s does not have', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(['TypeError', `\`options\` has no key \`${key}\``]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it('throw a TypeError for options that are not a plain object', () => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.addSheet('A', new Map() as never))).toEqual([
        'TypeError',
        '`options` is a Map instance, not a plain object',
      ]);
      expect(thrown(() => book.addSheet('A', 1 as never))).toEqual([
        'TypeError',
        '`options` is not an object',
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it('throw for a value inside an option that JSON has none for', () => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.style('S', { font: { size: Number.NaN } }))).toEqual([
        'RangeError',
        'the value at "/font/size" is NaN, which JSON has no number for',
      ]);
      expect(thrown(() => book.style('S', { fill: new Map() as never }))).toEqual([
        'TypeError',
        'the value at "/fill" is a Map instance, which is no JSON value',
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});
