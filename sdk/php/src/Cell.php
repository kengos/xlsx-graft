<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Functions that build a tagged cell, for a cell that needs more than a plain
 * value: a text that looks like a number, a formula, a style on a value.
 *
 * ```php
 * Cell::string('007');                  // ['string' => '007']
 * Cell::number(3, 'Head');              // ['number' => 3, 'style' => 'Head']
 * Cell::formula('SUM(B2:B9)', 6);       // ['formula' => 'SUM(B2:B9)', 'result' => 6]
 * Cell::value(null);                    // ['value' => null], an empty cell
 * ```
 *
 * Each returns an array with the engine's names as its keys: the tag, then
 * `result` and `array` (only for {@see self::formula()}), then `style`, the
 * name of a style. A `$style`, a `$result` or an `$array` that is null adds no
 * key. No value is converted, except by {@see self::durationSeconds()}, and
 * the engine checks what the value holds.
 *
 * Excel shows a date, a time or an elapsed time as a number, and
 * {@see XlsxReader} reads it as one, unless the format of its cell is a date
 * format: give it a style whose `numberFormat` is one.
 *
 * In this version of the package, {@see WriteSession::rawOp()} is the one
 * method that takes such an array: in the `cells` of a row, or as the keys of a
 * `cell` op beside `op`, `sheet` and `at`.
 */
final class Cell
{
    private function __construct() {}

    /**
     * A string cell.
     *
     * @return array<string, mixed>
     */
    public static function string(string $value, ?string $style = null): array
    {
        return self::tagged('string', $value, $style);
    }

    /**
     * A number cell.
     *
     * @return array<string, mixed>
     *
     * @throws \InvalidArgumentException for NAN and INF
     */
    public static function number(int|float $value, ?string $style = null): array
    {
        return self::tagged('number', self::held('value', $value), $style);
    }

    /**
     * A boolean cell.
     *
     * @return array<string, mixed>
     */
    public static function bool(bool $value, ?string $style = null): array
    {
        return self::tagged('bool', $value, $style);
    }

    /**
     * A date from a text such as `'2024-01-31'`.
     *
     * @return array<string, mixed>
     */
    public static function date(string $value, ?string $style = null): array
    {
        return self::tagged('date', $value, $style);
    }

    /**
     * A time of day from a text such as `'08:30:00.500'`.
     *
     * @return array<string, mixed>
     */
    public static function time(string $value, ?string $style = null): array
    {
        return self::tagged('time', $value, $style);
    }

    /**
     * A date-time from a text such as `'2024-01-31T08:30:00.123'`.
     *
     * @return array<string, mixed>
     */
    public static function datetime(string $value, ?string $style = null): array
    {
        return self::tagged('datetime', $value, $style);
    }

    /**
     * An elapsed time from a text of hours, minutes and, when given, seconds:
     * `'36:15:00'` and `'36:15'` are 36 hours and 15 minutes.
     *
     * @return array<string, mixed>
     */
    public static function duration(string $value, ?string $style = null): array
    {
        return self::tagged('duration', $value, $style);
    }

    /**
     * An elapsed time from a number of seconds, as {@see Row} gives one that
     * was read, rounded to the millisecond, a half away from zero. The engine
     * refuses one that is negative after that.
     *
     * @return array<string, mixed>
     *
     * @throws \InvalidArgumentException for NAN, INF and a number whose milliseconds an int does not hold
     */
    public static function durationSeconds(int|float $seconds, ?string $style = null): array
    {
        return self::tagged('duration', DurationText::ofSeconds($seconds), $style);
    }

    /**
     * An error value from its text, such as `'#N/A'`.
     *
     * @return array<string, mixed>
     */
    public static function error(string $value, ?string $style = null): array
    {
        return self::tagged('error', $value, $style);
    }

    /**
     * A value read by the type of its column; null is an empty cell.
     *
     * @return array<string, mixed>
     *
     * @throws \InvalidArgumentException for NAN and INF
     */
    public static function value(string|int|float|bool|null $value, ?string $style = null): array
    {
        return self::tagged('value', self::held('value', $value), $style);
    }

    /**
     * A formula, without the leading `=`.
     *
     * @param string|int|float|bool|null $result the value it was last calculated to
     * @param string|null $array the range an array formula fills, such as `'B2:B9'`
     *
     * @return array<string, mixed>
     *
     * @throws \InvalidArgumentException for a `$result` that is NAN or INF
     */
    public static function formula(string $text, string|int|float|bool|null $result = null, ?string $array = null, ?string $style = null): array
    {
        $cell = ['formula' => $text];
        if ($result !== null) {
            $cell['result'] = self::held('result', $result);
        }
        if ($array !== null) {
            $cell['array'] = $array;
        }

        return self::styled($cell, $style);
    }

    /** @return array<string, mixed> */
    private static function tagged(string $tag, string|int|float|bool|null $value, ?string $style): array
    {
        return self::styled([$tag => $value], $style);
    }

    /**
     * @param array<string, mixed> $cell
     *
     * @return array<string, mixed>
     */
    private static function styled(array $cell, ?string $style): array
    {
        return $style === null ? $cell : [...$cell, 'style' => $style];
    }

    /** `$value`, given as the argument `$name`, unless it is NAN or INF. */
    private static function held(string $name, string|int|float|bool|null $value): string|int|float|bool|null
    {
        if (is_float($value) && !is_finite($value)) {
            throw new \InvalidArgumentException("{$name} is ".var_export($value, true).', which no cell holds');
        }

        return $value;
    }
}
