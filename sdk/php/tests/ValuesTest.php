<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\CellError;
use XlsxGraft\TimeOfDay;

final class ValuesTest extends TestCase
{
    public function testEachValueOfThePackagesOwnPrintsAsTheCliDoes(): void
    {
        self::assertSame('0099-01-31', (string) new CalendarDate(99, 1, 31));
        self::assertSame('08:30:00.005', (string) new TimeOfDay(8, 30, 0, 5));
        self::assertSame('#N/A', (string) new CellError('#N/A'));
    }

    /** @return iterable<string, array{callable(): object, string}> */
    public static function outOfRange(): iterable
    {
        yield 'year 0' => [static fn(): object => new CalendarDate(0, 1, 1), 'year is 0, not from 1 to 9999'];
        yield 'year 10000' => [static fn(): object => new CalendarDate(10000, 1, 1), 'year is 10000, not from 1 to 9999'];
        yield 'month 0' => [static fn(): object => new CalendarDate(2026, 0, 1), 'month is 0, not from 1 to 12'];
        yield 'month 13, the day out of range too' => [static fn(): object => new CalendarDate(2026, 13, 40), 'month is 13, not from 1 to 12'];
        yield 'day 0' => [static fn(): object => new CalendarDate(2026, 1, 0), 'day is 0, not from 1 to 31 (2026-01)'];
        yield 'February 30' => [static fn(): object => new CalendarDate(2026, 2, 30), 'day is 30, not from 1 to 28 (2026-02)'];
        yield 'February 30 of a leap year' => [static fn(): object => new CalendarDate(2024, 2, 30), 'day is 30, not from 1 to 29 (2024-02)'];
        yield 'November 31 of a year of two digits' => [static fn(): object => new CalendarDate(99, 11, 31), 'day is 31, not from 1 to 30 (0099-11)'];
        yield 'hour -1' => [static fn(): object => new TimeOfDay(-1, 0, 0, 0), 'hour is -1, not from 0 to 23'];
        yield 'hour 24, the rest out of range too' => [static fn(): object => new TimeOfDay(24, 99, -1, 5000), 'hour is 24, not from 0 to 23'];
        yield 'minute -1' => [static fn(): object => new TimeOfDay(0, -1, 0, 0), 'minute is -1, not from 0 to 59'];
        yield 'minute 60' => [static fn(): object => new TimeOfDay(0, 60, 0, 0), 'minute is 60, not from 0 to 59'];
        yield 'second -1' => [static fn(): object => new TimeOfDay(0, 0, -1, 0), 'second is -1, not from 0 to 59'];
        yield 'second 60' => [static fn(): object => new TimeOfDay(0, 0, 60, 0), 'second is 60, not from 0 to 59'];
        yield 'millisecond -1' => [static fn(): object => new TimeOfDay(0, 0, 0, -1), 'millisecond is -1, not from 0 to 999'];
        yield 'millisecond 1000' => [static fn(): object => new TimeOfDay(0, 0, 0, 1000), 'millisecond is 1000, not from 0 to 999'];
    }

    /** @param callable(): object $make */
    #[DataProvider('outOfRange')]
    public function testAPartOutsideItsRangeThrows(callable $make, string $message): void
    {
        $this->expectExceptionObject(new \InvalidArgumentException($message));
        $make();
    }

    public function testTheFirstAndLastTimeOfADayAreMade(): void
    {
        self::assertSame('00:00:00.000', (string) new TimeOfDay(0, 0, 0, 0));
        self::assertSame('23:59:59.999', (string) new TimeOfDay(23, 59, 59, 999));
    }

    public function testADateIsMadeWhenTheCalendarHasIt(): void
    {
        $made = $expected = [];
        foreach ([1, 1900, 2000, 2023, 2024, 9999] as $year) {
            for ($month = 0; $month <= 99; $month++) {
                for ($day = 0; $day <= 99; $day++) {
                    if (checkdate($month, $day, $year)) {
                        $expected[] = sprintf('%04d-%02d-%02d', $year, $month, $day);
                    }

                    try {
                        $made[] = (string) new CalendarDate($year, $month, $day);
                    } catch (\InvalidArgumentException) {
                    }
                }
            }
        }

        self::assertCount(4 * 365 + 2 * 366, $expected);
        self::assertSame($expected, $made);
    }
}
