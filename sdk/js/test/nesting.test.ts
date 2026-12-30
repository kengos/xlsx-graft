/** How deep the policy, the rules and an op may be nested, at the entries that take them. */

import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  PolicyInvalidError,
  Verifier,
  type VerifyRules,
  type WriteCreateOptions,
  Writer,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { thrown } from './support/thrown.js';

const TABLE = fixture('table.xlsx');

/** `depth` arrays, each in the one before it. */
function arrays(depth: number): unknown[] {
  let value: unknown[] = [];
  for (let i = 1; i < depth; i++) {
    value = [value];
  }
  return value;
}

/** `depth` objects, each under the key `a` of the one before it. */
function objects(depth: number): object {
  let value: object = {};
  for (let i = 1; i < depth; i++) {
    value = { a: value };
  }
  return value;
}

/** `pointer`, of more than 200 characters, as a message quotes it. */
function cut(pointer: string): string {
  return `${pointer.slice(0, 200)}...`;
}

/** What is thrown for the array `depth` arrays deep under `key` of `what`. */
function tooDeep(what: string, key: string, depth: number): [string, string] {
  const pointer = `/${what}/${key}${'/0'.repeat(depth - 1)}`;
  return ['RangeError', `the value at "${cut(pointer)}" is an array nested more than 100 deep`];
}

const MAKERS = [
  ['Verifier', Verifier],
  ['Writer', Writer],
] as const;

const RULES = ['targets', 'bestEffort', 'allowFunctions', 'allowParts', 'failOn'];

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the policy', () => {
  // The policy is the first of the 100.
  it.each(MAKERS)('is given to the engine 100 deep, in a %s', (_, Made) => {
    for (const policy of [{ maxEntries: arrays(99) }, { maxEntries: objects(99) }]) {
      expect(() => new Made({ policy })).toThrow(PolicyInvalidError);
    }
  });

  it.each(MAKERS)(
    'throws a RangeError when it is deeper, before a %s looks for the addon',
    (_, Made) => {
      vi.stubEnv('XLSX_GRAFT_ADDON', '');
      for (const depth of [100, 200, 100_000]) {
        const policy = { maxEntries: arrays(depth) };
        expect(thrown(() => new Made({ policy }))).toEqual(tooDeep('policy', 'maxEntries', 100));
      }
      const policy = { maxEntries: objects(100) };
      expect(thrown(() => new Made({ policy }))).toEqual([
        'RangeError',
        `the value at "${cut(`/policy/maxEntries${'/a'.repeat(99)}`)}" is an object nested more than 100 deep`,
      ]);
    },
  );
});

describe('the policy that contains itself', () => {
  // `count` arrays, each in the one before it, and the first again in the last.
  function loop(count: number): unknown[] {
    const last: unknown[] = [];
    let first = last;
    for (let i = 1; i < count; i++) {
      first = [first];
    }
    last.push(first);
    return first;
  }

  // The policy is the first of the 100.
  it.each(MAKERS)('throws a TypeError in a %s when the loop ends within the 100', (_, Made) => {
    expect(thrown(() => new Made({ policy: { maxEntries: loop(99) } }))).toEqual([
      'TypeError',
      `the value at "${cut(`/policy/maxEntries${'/0'.repeat(99)}`)}" refers to an object that contains it`,
    ]);
  });

  it.each(MAKERS)('throws a RangeError in a %s when the loop is longer', (_, Made) => {
    const policy = { maxEntries: loop(100) };
    expect(thrown(() => new Made({ policy }))).toEqual(tooDeep('policy', 'maxEntries', 100));
  });
});

describe.each(RULES)('the rule `%s`', (rule) => {
  const rules = (depth: number) => ({ [rule]: arrays(depth) }) as VerifyRules;

  // The rules are the first of the 100.
  it('is given to the engine 100 deep', () => {
    const verified = new Verifier().verify(TABLE, rules(99));
    expect([verified.success, verified.error]).toEqual([false, null]);
    expect(verified.diagnostics.map((d) => d.code)).toEqual(['rules_invalid']);
    const written = new Writer().createBytes({ rules: rules(99) }, () => {});
    expect(written.success).toBe(false);
    expect(written.diagnostics.map((d) => d.code)).toEqual(['rules_invalid']);
  });

  it('throws a RangeError when it is deeper, before the workbook is opened', () => {
    for (const depth of [100, 200]) {
      const call = () => new Verifier().verify('/nowhere/book.xlsx', rules(depth));
      expect(thrown(call)).toEqual(tooDeep('rules', rule, 100));
      const bytes = () => new Verifier().verifyBytes(new Uint8Array(), rules(depth));
      expect(thrown(bytes)).toEqual(tooDeep('rules', rule, 100));
    }
  });

  it('throws a RangeError when it is deeper, before the build of a Writer is called', () => {
    const build = vi.fn();
    const call = () => new Writer().createBytes({ rules: rules(100) }, build);
    expect(thrown(call)).toEqual(tooDeep('rules', rule, 100));
    expect(build).not.toHaveBeenCalled();
  });
});

describe('the rules', () => {
  it('may hold many arrays side by side', () => {
    const targets = Array.from({ length: 200 }, () => []);
    const result = new Verifier().verify(TABLE, { targets } as unknown as VerifyRules);
    expect(result.diagnostics.map((d) => d.code)).toContain('rules_invalid');
  });

  it('throw a TypeError when they contain themselves', () => {
    const targets: unknown[] = [];
    targets.push(targets);
    expect(thrown(() => new Verifier().verify(TABLE, { targets } as VerifyRules))).toEqual([
      'TypeError',
      'the value at "/rules/targets/0" refers to an object that contains it',
    ]);
  });
});

describe('a value of an op and `default`', () => {
  it('are given to the engine deeper than 100', () => {
    for (const depth of [101, 200]) {
      const op = { op: 'x', a: arrays(depth) };
      const raw = new Writer().createBytes({}, (book) => book.rawOp(op));
      expect(raw.diagnostics.map((d) => d.code)).toEqual(['op_invalid']);
      const options = { default: { font: arrays(depth) } } as unknown as WriteCreateOptions;
      const created = new Writer().createBytes(options, () => {});
      expect(created.diagnostics.map((d) => d.code)).toEqual(['op_invalid']);
    }
  });
});
