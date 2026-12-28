<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * A date cell: a day with no time and no zone, as the workbook gives it.
 * PHP has no type for a date alone, and a `DateTimeImmutable` would put it
 * at a midnight in some zone the workbook never gave.
 */
final readonly class CalendarDate implements \Stringable
{
    /**
     * @param int $year 1 to 9999
     * @param int $month 1 to 12
     * @param int $day 1 to the last day of the month
     *
     * @throws \InvalidArgumentException for a part outside its range
     */
    public function __construct(
        public int $year,
        public int $month,
        public int $day,
    ) {
        PartRange::check('year', $year, 1, 9999);
        PartRange::check('month', $month, 1, 12);
        PartRange::check('day', $day, 1, self::lastDay($year, $month), sprintf(' (%04d-%02d)', $year, $month));
    }

    /** `2024-01-31`. */
    public function __toString(): string
    {
        return sprintf('%04d-%02d-%02d', $this->year, $this->month, $this->day);
    }

    /** The last day of `$month` in the proleptic Gregorian calendar. */
    private static function lastDay(int $year, int $month): int
    {
        return match ($month) {
            2 => $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0) ? 29 : 28,
            4, 6, 9, 11 => 30,
            default => 31,
        };
    }
}
