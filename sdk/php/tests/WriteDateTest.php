<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\WriteDate;

/** A date of the workbook's properties as the `save` op holds it. */
final class WriteDateTest extends TestCase
{
    /** @return iterable<string, array{\DateTimeInterface|null, string|null}> */
    public static function dates(): iterable
    {
        yield 'null' => [null, null];
        yield 'UTC' => [new \DateTimeImmutable('2024-01-31T08:30:59Z'), '2024-01-31T08:30:59Z'];
        yield 'a zone with an offset' => [new \DateTimeImmutable('2024-01-01T08:30:00+09:00'), '2023-12-31T23:30:00Z'];
        yield 'a named zone in summer time' => [new \DateTime('2024-07-01 12:00', new \DateTimeZone('America/New_York')), '2024-07-01T16:00:00Z'];
        yield 'a part of a second is cut off' => [new \DateTimeImmutable('2024-01-31T08:30:59.999999Z'), '2024-01-31T08:30:59Z'];
        yield 'a part of a second before 1970 is cut off' => [new \DateTimeImmutable('1969-12-31T23:59:58.5Z'), '1969-12-31T23:59:58Z'];
        yield 'the first second of the year 1' => [new \DateTimeImmutable('0001-01-01T00:00:00Z'), '0001-01-01T00:00:00Z'];
        yield 'the year 0 in its own zone, 1 in UTC' => [new \DateTimeImmutable('0000-12-31T23:00:00-05:00'), '0001-01-01T04:00:00Z'];
        yield 'the last second of the year 9999' => [new \DateTimeImmutable('9999-12-31T23:59:59.9Z'), '9999-12-31T23:59:59Z'];
        yield 'the year 10000 in its own zone, 9999 in UTC' => [new \DateTimeImmutable('+010000-01-01T00:30:00+01:00'), '9999-12-31T23:30:00Z'];
    }

    #[DataProvider('dates')]
    public function testADateIsWrittenInUtcToTheSecond(?\DateTimeInterface $date, ?string $text): void
    {
        self::assertSame($text, WriteDate::text($date, 'created'));
    }

    public function testTheDateGivenIsNotChanged(): void
    {
        $date = new \DateTime('2024-01-01T08:30:00+09:00');
        WriteDate::text($date, 'created');

        self::assertSame('2024-01-01T08:30:00+09:00', $date->format(DATE_ATOM));
    }

    /** @return iterable<string, array{string, string}> the date, and the year in UTC that the message names */
    public static function refusedDates(): iterable
    {
        yield 'the first second of the year 10000' => ['+010000-01-01T00:00:00Z', '10000'];
        yield 'the year 9999 in its own zone, 10000 in UTC' => ['9999-12-31T23:30:00-01:00', '10000'];
        yield 'the last second of the year -1' => ['-000001-12-31T23:59:59Z', '-1'];
        yield 'the year 0 in its own zone, -1 in UTC' => ['0000-01-01T00:30:00+01:00', '-1'];
        yield 'the last second of the year 0' => ['0000-12-31T23:59:59Z', '0'];
        yield 'the year 1 in its own zone, 0 in UTC' => ['0001-01-01T00:00:00+09:00', '0'];
    }

    #[DataProvider('refusedDates')]
    public function testAYearThatIsNotFrom1To9999InUtcIsRefused(string $date, string $year): void
    {
        try {
            WriteDate::text(new \DateTimeImmutable($date), 'modified');
            self::fail("{$date} was written");
        } catch (\InvalidArgumentException $e) {
            self::assertSame("modified is in the year {$year} in UTC, which is not from 1 to 9999", $e->getMessage());
        }
    }
}
