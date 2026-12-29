<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes an elapsed time as the engine reads it.
 *
 * @internal
 */
final class DurationText
{
    /** The most whole seconds, and the least when negative, whose milliseconds an int holds. */
    private const MOST_SECONDS = 9_223_372_036_854_775;

    /** 2^63, the first number of milliseconds past what an int holds. */
    private const TOO_LONG = 9_223_372_036_854_775_808.0;

    /**
     * `$seconds` as `h:mm:ss.sss`, the hours not wrapped at a day. A float is
     * multiplied by 1000 and that product is rounded to the nearest
     * millisecond, a half away from zero. A length that is still negative
     * after that starts with `-`, which the engine refuses.
     *
     * @throws \InvalidArgumentException for NAN, INF and a length whose milliseconds an int does not hold
     */
    public static function ofSeconds(int|float $seconds): string
    {
        $size = is_int($seconds) ? self::ofInt($seconds) : self::ofFloat($seconds);
        $sign = $seconds < 0 && $size > 0 ? '-' : '';

        return sprintf('%s%d:%02d:%02d.%03d', $sign, intdiv($size, 3_600_000), intdiv($size, 60_000) % 60, intdiv($size, 1000) % 60, $size % 1000);
    }

    /** The milliseconds of `$seconds`, without its sign. */
    private static function ofInt(int $seconds): int
    {
        if ($seconds > self::MOST_SECONDS || $seconds < -self::MOST_SECONDS) {
            throw self::tooLong((string) $seconds);
        }

        return abs($seconds) * 1000;
    }

    /**
     * The milliseconds of `$seconds`, without its sign. It does not use
     * round(), whose result just below a half depends on the version of PHP.
     */
    private static function ofFloat(float $seconds): int
    {
        is_finite($seconds) || throw new \InvalidArgumentException('seconds is '.var_export($seconds, true).', which is no length of time');
        $exact = abs($seconds * 1000.0);
        $whole = floor($exact);
        $size = $exact - $whole >= 0.5 ? $whole + 1.0 : $whole;
        $size < self::TOO_LONG || throw self::tooLong(var_export($seconds, true));

        return (int) $size;
    }

    private static function tooLong(string $seconds): \InvalidArgumentException
    {
        return new \InvalidArgumentException("seconds is {$seconds}, which is too long to write in milliseconds");
    }
}
