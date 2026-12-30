/** `Quoted`, how a message quotes text of the caller: on one line, and cut. */

import { describe, expect, it } from 'vitest';
import * as quoted from '../src/quoted.js';

const x = (count: number): string => 'x'.repeat(count);

describe('quoted.of', () => {
  it.each<[string, string]>([
    ['a control character', 'a\x1bb'],
    ['a run of line breaks and a tab', 'a\r\n\tb'],
    ['a format character', 'a\u{202E}b'],
    ['a zero width joiner', 'a\u{200D}b'],
    ['a private use character', 'a\u{E000}b'],
    ['an unassigned character', 'a\u{378}b'],
    ['a lone surrogate', 'a\ud800b'],
    ['a line separator', 'a\u{2028}b'],
    ['a paragraph separator', 'a\u{2029}b'],
    ['a run of all of these', 'a\n\u{202E}\u{E000}\ud800\u{2028}\u{2029}b'],
  ])('writes %s as one space', (_, text) => {
    expect(quoted.of(text)).toBe('a b');
  });

  it.each<[string, string]>([
    ['nothing', ''],
    ['spaces at both ends and two inside', '  a  b '],
    ['spaces that are not the ASCII one', '\u{A0}a\u{3000}'],
    ['the characters of names', '表 é e\u{301} 😀 \'a\' "b" ~1/0'],
    ['200 characters', x(200)],
    ['200 characters of two code units each', '😀'.repeat(200)],
  ])('leaves %s as it is', (_, text) => {
    expect(quoted.of(text)).toBe(text);
  });

  it.each<[string, string, string]>([
    ['201 characters', x(201), `${x(200)}...`],
    ['a long text', '表'.repeat(1000), `${'表'.repeat(200)}...`],
    ['a 200th character of two code units', `${x(199)}😀y`, `${x(199)}😀...`],
    ['201 characters of two code units each', '😀'.repeat(201), `${'😀'.repeat(200)}...`],
    ['a 200th character with a mark after it', `${x(199)}e\u{301}`, `${x(199)}e...`],
    ['spaces at both ends', ` ${x(199)} `, ` ${x(199)}...`],
    ['a long run that becomes one space', `a${'\n'.repeat(300)}b`, 'a b'],
    ['line breaks before the cut', `${'a\r\n'.repeat(150)}`, `${'a '.repeat(100)}...`],
  ])('cuts after 200 characters: %s', (_, text, expected) => {
    expect(quoted.of(text)).toBe(expected);
  });
});

// A generator of the same numbers in [0, 1) in every run.
function seeded(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1_664_525) + 1_013_904_223) >>> 0;
    return state / 2 ** 32;
  };
}

describe('quoted.of, of any text', () => {
  const PLAIN = ['a', ' ', '表', 'é', '😀', '.'];
  const HIDDEN = ['\n', '\r', '\x00', '\x1b', '\u{202E}', '\u{2028}', '\ud800', '\udc00'];
  const random = seeded(404);
  const text = (alphabet: readonly string[]): string =>
    Array.from(
      { length: Math.floor(random() * 500) },
      () => alphabet[Math.floor(random() * alphabet.length)],
    ).join('');

  it('is one line of at most 203 characters, none of them a half', () => {
    for (let i = 0; i < 500; i++) {
      const out = quoted.of(text([...PLAIN, ...HIDDEN]));
      expect(out).not.toMatch(/[\p{C}\p{Zl}\p{Zp}]/u);
      expect([...out].length).toBeLessThanOrEqual(203);
      expect(out.isWellFormed()).toBe(true);
    }
  });

  it('is a plain text of at most 200 characters itself, and its start when longer', () => {
    for (let i = 0; i < 500; i++) {
      const given = text(PLAIN);
      const characters = [...given];
      const cut = `${characters.slice(0, 200).join('')}...`;
      expect(quoted.of(given)).toBe(characters.length <= 200 ? given : cut);
    }
  });
});
