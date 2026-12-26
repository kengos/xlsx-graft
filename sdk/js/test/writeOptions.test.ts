/** How often, when and from where the entries of a `Writer` read their options. */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { Writer } from '../src/index.js';
import { fixture } from './support/engine.js';
import { counting } from './support/objects.js';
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

const create = (options: object) => writer.create(output(), options, () => {});
const open = (options: object) => writer.open(fixture('table.xlsx'), output(), options, () => {});

const rules = { targets: ['excel >= 2016'] };
const RULED = '"rules":{"targets":["excel >= 2016"]}';
const at = new Date('2026-12-15T00:30:05Z');
const AT = '"2026-12-15T00:30:05Z"';

/** The lines of a session that sent no op. */
const lines = (first: string, save = '{"op":"save"}'): string => `${first}\n${save}\n`;

describe('an option of a call of a Writer', () => {
  const dated = (first: string, key: string): string =>
    lines(first, `{"op":"save","properties":{"${key}":${AT}}}`);

  it.each<[string, string, unknown, string, (options: object) => unknown]>([
    ['rules', 'create', rules, lines(`{"op":"create",${RULED}}`), create],
    ['timezone', 'create', 'Asia/Tokyo', lines('{"op":"create"}'), create],
    ['default', 'create', {}, lines('{"op":"create","default":{}}'), create],
    ['created', 'create', at, dated('{"op":"create"}', 'created'), create],
    ['modified', 'create', at, dated('{"op":"create"}', 'modified'), create],
    ['rules', 'open', rules, lines(`{"op":"open",${RULED}}`), open],
    ['timezone', 'open', 'Asia/Tokyo', lines('{"op":"open"}'), open],
    ['modified', 'open', at, dated('{"op":"open"}', 'modified'), open],
  ])('is read once: `%s` of %s', (key, _, value, sent, call) => {
    const { object, reads } = counting(key, value);
    call(object);
    expect(spy.sent()).toBe(sent);
    expect(reads()).toBe(1);
  });

  it.each([
    ['create', create],
    ['open', open],
  ])('is written as it was first read: the rules given to %s', (op, call) => {
    let reads = 0;
    call({
      get rules(): object {
        reads += 1;
        return reads === 1 ? rules : { bogus: 1 };
      },
    });
    expect(spy.sent()).toBe(lines(`{"op":"${op}",${RULED}}`));
  });

  it('is read before the zone and the path are checked, after the keys', () => {
    const read: string[] = [];
    const options = (keys: string[]): object => {
      const object = { timezone: 'no zone' };
      for (const key of keys) {
        Object.defineProperty(object, key, { enumerable: true, get: () => void read.push(key) });
      }
      return object;
    };
    const zone = 'timezone "no zone" is no zone Intl takes';
    expect(thrown(() => create(options(['bogus', 'created'])))[1]).toContain('no key `bogus`');
    expect(read).toEqual([]);
    expect(thrown(() => create(options(['created', 'default', 'modified', 'rules'])))[1]).toContain(
      zone,
    );
    expect(read).toEqual(['modified', 'rules', 'default', 'created']);
    read.length = 0;
    expect(thrown(() => open(options(['rules', 'modified'])))[1]).toContain(zone);
    expect(read).toEqual(['modified', 'rules']);
  });
});
