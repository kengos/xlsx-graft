import { describe, expect, it } from 'vitest';
import { CalendarDate, CellError, TimeOfDay } from '../src/index.js';
import { Zone } from '../src/zone.js';

describe('the values', () => {
  it('print as ISO 8601 writes them, and an error value as its text', () => {
    expect(String(new CalendarDate(987, 1, 2))).toBe('0987-01-02');
    expect(String(new TimeOfDay(9, 5, 7, 42))).toBe('09:05:07.042');
    expect(`${new CellError('#DIV/0!')}`).toBe('#DIV/0!');
  });
});

describe('Zone', () => {
  it('places a wall-clock time at the offset the zone has then', () => {
    const tokyo = new Zone('Asia/Tokyo');
    expect(tokyo.place([2024, 1, 31, 9, 0, 0, 250])).toEqual(new Date('2024-01-31T00:00:00.250Z'));
    const newYork = new Zone('America/New_York');
    expect(newYork.place([2024, 7, 1, 12, 0, 0, 0])).toEqual(new Date('2024-07-01T16:00:00Z'));
    expect(newYork.place([1900, 3, 1, 0, 0, 0, 0])).toEqual(new Date('1900-03-01T05:00:00Z'));
  });

  it('says why a time the daylight saving skips or repeats has no one instant', () => {
    const newYork = new Zone('America/New_York');
    expect(newYork.place([2024, 3, 10, 2, 30, 0, 0])).toBe('skipped');
    expect(newYork.place([2024, 11, 3, 1, 30, 0, 0])).toBe('repeated');
  });

  it('takes a year below 100 as written', () => {
    expect(new Zone('UTC').place([99, 12, 31, 0, 0, 0, 0])).toEqual(
      new Date('0099-12-31T00:00:00Z'),
    );
    expect(new Zone('+09:00').place([99, 12, 31, 9, 0, 0, 0])).toEqual(
      new Date('0099-12-31T00:00:00Z'),
    );
  });
});

describe('Zone.wall', () => {
  it.each<[string, string, readonly number[]]>([
    ['UTC', '2024-01-31T12:34:56.789Z', [2024, 1, 31, 12, 34, 56, 789]],
    ['Asia/Tokyo', '2024-01-31T12:34:56.789Z', [2024, 1, 31, 21, 34, 56, 789]],
    ['+09:00', '2024-01-31T12:34:56.789Z', [2024, 1, 31, 21, 34, 56, 789]],
    ['America/New_York', '2024-03-10T06:59:59.999Z', [2024, 3, 10, 1, 59, 59, 999]],
    ['America/New_York', '2024-03-10T07:00:00.000Z', [2024, 3, 10, 3, 0, 0, 0]],
    ['America/New_York', '2024-11-03T05:30:00.000Z', [2024, 11, 3, 1, 30, 0, 0]],
    ['America/New_York', '2024-11-03T06:30:00.000Z', [2024, 11, 3, 1, 30, 0, 0]],
    ['Asia/Tokyo', '1969-12-31T23:59:59.999Z', [1970, 1, 1, 8, 59, 59, 999]],
    ['Asia/Tokyo', '1880-01-01T00:00:00.000Z', [1880, 1, 1, 9, 18, 59, 0]],
    ['+09:00', '0099-12-31T00:00:00.000Z', [99, 12, 31, 9, 0, 0, 0]],
    ['UTC', '0000-06-15T00:00:00.000Z', [0, 6, 15, 0, 0, 0, 0]],
    ['+09:00', '0000-06-15T00:00:00.000Z', [0, 6, 15, 9, 0, 0, 0]],
    ['+09:00', '9999-12-31T23:00:00.000Z', [10000, 1, 1, 8, 0, 0, 0]],
    ['-09:00', '0000-01-01T00:00:00.000Z', [-1, 12, 31, 15, 0, 0, 0]],
  ])('gives the wall-clock time in %s at %s', (zone, instant, wall) => {
    expect(new Zone(zone).wall(Date.parse(instant))).toEqual(wall);
  });

  it('places a wall-clock time of the year 0 at the offset the zone has then', () => {
    expect(new Zone('+09:00').place([0, 6, 15, 9, 0, 0, 0])).toEqual(
      new Date('0000-06-15T00:00:00.000Z'),
    );
  });
});
