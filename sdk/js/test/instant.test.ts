import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as instant from '../src/instant.js';

describe('instant.of', () => {
  class Shifted extends Date {
    override getTime(): number {
      return super.getTime() + 1;
    }
  }

  it.each<[string, Date, number]>([
    ['a Date', new Date('1970-01-01T00:00:01.234Z'), 1234],
    ['an invalid Date', new Date(Number.NaN), Number.NaN],
    ['a Date of another realm', runInNewContext('new Date(1234)'), 1234],
    ['a Date whose class has a getTime of its own', new Shifted(1234), 1234],
    ['a Date with a getTime of its own', Object.assign(new Date(1234), { getTime: () => 1 }), 1234],
  ])('gives the time value of %s', (_, date, ms) => {
    expect(instant.of(date)).toBe(ms);
  });
});
