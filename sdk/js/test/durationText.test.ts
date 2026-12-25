import { describe, expect, it } from 'vitest';
import * as durationText from '../src/durationText.js';

describe('durationText.of', () => {
  it.each<[number, string]>([
    [0, '0:00:00.000'],
    [1, '0:00:00.001'],
    [999.9, '0:00:00.999'],
    [61_001, '0:01:01.001'],
    [129_600_250, '36:00:00.250'],
    [-1500, '-0:00:01.500'],
    [-0.5, '0:00:00.000'],
    [1e25, '2777777777777778029:26:09.664'],
  ])('writes %d milliseconds as %s', (milliseconds, text) => {
    expect(durationText.of(milliseconds)).toBe(text);
  });

  it('writes a huge number with no exponent', () => {
    expect(durationText.of(1e300)).toMatch(/^\d{294}:\d\d:\d\d\.\d{3}$/);
  });
});
