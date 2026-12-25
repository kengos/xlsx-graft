import { describe, expect, it } from 'vitest';
import * as sessionLines from '../src/sessionLines.js';

describe('sessionLines', () => {
  it('makes the create, open and save lines with no options', () => {
    expect([sessionLines.create({}), sessionLines.open({}), sessionLines.save({})]).toEqual([
      '{"op":"create"}',
      '{"op":"open"}',
      '{"op":"save"}',
    ]);
  });

  it('writes the default with no key that is undefined, before the rules', () => {
    const options = {
      default: { font: undefined, rowHeight: 20 },
      rules: { failOn: 'warn' },
    };
    expect(sessionLines.create(options)).toBe(
      '{"op":"create","default":{"rowHeight":20},"rules":{"failOn":"warn"}}',
    );
    expect(sessionLines.open(options)).toBe('{"op":"open","rules":{"failOn":"warn"}}');
  });

  it('writes a lone surrogate of a rule as U+FFFD', () => {
    expect(sessionLines.open({ rules: { targets: ['\uD800'] } })).toBe(
      '{"op":"open","rules":{"targets":["\uFFFD"]}}',
    );
  });
});
