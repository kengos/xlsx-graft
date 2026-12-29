<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\DurationText;

/** The text of an elapsed time given in seconds, and the seconds that have none. */
final class DurationTextTest extends TestCase
{
    /** @return iterable<string, array{int|float, string}> */
    public static function lengths(): iterable
    {
        yield '0' => [0, '0:00:00.000'];
        yield '-0.0' => [-0.0, '0:00:00.000'];
        yield 'an int' => [130500, '36:15:00.000'];
        yield 'a negative int' => [-3661, '-1:01:01.000'];
        yield 'a float' => [3723.25, '1:02:03.250'];
        yield 'a float whose product is just below the millisecond' => [1.001, '0:00:01.001'];
        yield 'half a millisecond' => [0.0005, '0:00:00.001'];
        yield 'a product one float below 500.5 milliseconds, which round() of PHP 8.3 rounds up' => [0.5005, '0:00:00.500'];
        yield 'a product one float above -500.5 milliseconds' => [-0.5005, '-0:00:00.500'];
        yield 'minus half a millisecond' => [-0.0005, '-0:00:00.001'];
        yield 'less than minus half a millisecond' => [-0.0004, '0:00:00.000'];
        yield 'rounded up to a minute' => [59.9995, '0:01:00.000'];
        yield 'rounded up to an hour' => [3599.9995, '1:00:00.000'];
        yield 'rounded up to 100 hours' => [359999.9995, '100:00:00.000'];
        yield 'the most seconds as an int' => [9223372036854775, '2562047788015:12:55.000'];
        yield 'the least seconds as an int' => [-9223372036854775, '-2562047788015:12:55.000'];
        yield 'the largest float whose product is below 2^63' => [9223372036854774.0, '2562047788015:12:53.760'];
    }

    #[DataProvider('lengths')]
    public function testSecondsAreRoundedToTheMillisecondAwayFromZero(int|float $seconds, string $text): void
    {
        self::assertSame($text, DurationText::ofSeconds($seconds));
    }

    /** @return iterable<string, array{int|float, string}> */
    public static function refused(): iterable
    {
        yield 'NAN' => [NAN, 'seconds is NAN, which is no length of time'];
        yield 'INF' => [INF, 'seconds is INF, which is no length of time'];
        yield '-INF' => [-INF, 'seconds is -INF, which is no length of time'];
        yield 'an int one past the most' => [9223372036854776, 'seconds is 9223372036854776, which is too long to write in milliseconds'];
        yield 'an int one past the least' => [-9223372036854776, 'seconds is -9223372036854776, which is too long to write in milliseconds'];
        yield 'PHP_INT_MAX' => [PHP_INT_MAX, 'seconds is 9223372036854775807, which is too long to write in milliseconds'];
        yield 'PHP_INT_MIN' => [PHP_INT_MIN, 'seconds is -9223372036854775808, which is too long to write in milliseconds'];
        yield 'a float whose product is 2^63' => [9223372036854775.808, 'seconds is 9223372036854776.0, which is too long to write in milliseconds'];
        yield 'a float whose product is -2^63' => [-9223372036854775.808, 'seconds is -9223372036854776.0, which is too long to write in milliseconds'];
        yield 'a large float' => [1e300, 'seconds is 1.0E+300, which is too long to write in milliseconds'];
        yield 'a float whose product is infinite' => [PHP_FLOAT_MAX, 'seconds is 1.7976931348623157E+308, which is too long to write in milliseconds'];
    }

    #[DataProvider('refused')]
    public function testSecondsThatAreNoLengthOrTooLongAreRefused(int|float $seconds, string $message): void
    {
        // The message writes a float with the digits of this setting.
        $precision = (string) ini_set('serialize_precision', '-1');
        try {
            DurationText::ofSeconds($seconds);
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame([\InvalidArgumentException::class, $message], [$e::class, $e->getMessage()]);
        } finally {
            ini_set('serialize_precision', $precision);
        }
    }
}
