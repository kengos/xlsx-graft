<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes the value of one cell as JSON: a plain value as it is, and a date, a
 * time, an error value or an array as a tagged cell of the engine's reference
 * page `rows-json`.
 *
 * @internal
 */
final class CellJson
{
    /**
     * The JSON of a cell of a row. `$parent` and `$key` make the JSON pointer
     * of the cell, for the message of the exception; it is built only for a
     * cell that is not a plain value, as most are.
     *
     * @throws \InvalidArgumentException for a value that is no cell, and as {@see OpJson::named()} for an array
     */
    public static function of(mixed $value, string $parent, int $key): string
    {
        $plain = OpJson::plain($value);
        if ($plain !== null) {
            return $plain;
        }
        $pointer = "{$parent}/{$key}";
        $value === [] && throw OpJson::refused($pointer, 'is an empty array, which is no cell: give null to write no cell, or Cell::value(null) for an empty cell');

        return '{'.implode(',', self::tagged($value, $pointer)).'}';
    }

    /**
     * The members of a `cell` op that say what the cell holds, each
     * `"key":value`, by their keys: those of the tagged cell, or `value` for a
     * plain value, then `style` unless `$style` is null.
     *
     * @return array<array-key, string>
     *
     * @throws \InvalidArgumentException as {@see self::of()} does, and when both the cell and `$style` give a style
     */
    public static function members(mixed $value, ?string $style): array
    {
        $value === [] && throw OpJson::refused('/value', 'is an empty array, which is no cell value: null empties the cell');
        $plain = OpJson::plain($value);
        $members = $plain === null ? self::tagged($value, '/value') : ['value' => "\"value\":{$plain}"];
        if ($style === null) {
            return $members;
        }
        array_key_exists('style', $members) && throw OpJson::refused('/value', 'has the key style, and the argument style is given too: give the style once');

        return $members + OpJson::members(['style' => $style], '');
    }

    /**
     * The members of the tagged cell for `$value`, which is not a plain value
     * and not an empty array.
     *
     * @return array<array-key, string>
     */
    private static function tagged(mixed $value, string $pointer): array
    {
        return match (true) {
            $value instanceof CalendarDate => OpJson::members(['date' => (string) $value], $pointer),
            $value instanceof TimeOfDay => OpJson::members(['time' => (string) $value], $pointer),
            $value instanceof CellError => OpJson::members(['error' => $value->text], $pointer),
            $value instanceof \DateTimeInterface => OpJson::members(['datetime' => self::datetime($value, $pointer)], $pointer),
            is_array($value) => self::ofArray($value, $pointer),
            is_float($value), is_string($value) => throw OpJson::notPlain($value, $pointer),
            default => throw OpJson::refused($pointer, self::whyNoCell($value)),
        };
    }

    /**
     * The clock time of `$value` in its own zone, the part of a millisecond
     * cut off. The methods of a class of the caller's are not called, as
     * `format()` could return any text.
     */
    private static function datetime(\DateTimeInterface $value, string $pointer): string
    {
        $builtIn = $value::class === \DateTimeImmutable::class || $value::class === \DateTime::class;
        $read = $builtIn ? $value : \DateTimeImmutable::createFromInterface($value);
        $year = (int) $read->format('Y');
        $year >= 1 && $year <= 9999 || throw OpJson::refused($pointer, "is a date-time in the year {$year}, which is not from 1 to 9999");

        return $read->format('Y-m-d\TH:i:s.v');
    }

    /**
     * @param array<mixed> $cell
     *
     * @return array<array-key, string>
     */
    private static function ofArray(array $cell, string $pointer): array
    {
        array_is_list($cell) && throw OpJson::refused($pointer, "is a list array, which is no cell: a cell is one value, or a tagged cell such as ['string' => '007']");
        foreach ($cell as $key => $member) {
            // A key that is not UTF-8 stays out of the message: OpJson::members() refuses it below.
            if (self::isConverted($member) && OpJson::plain((string) $key) !== null) {
                throw OpJson::refused(OpJson::pointer($pointer, CamelCase::key((string) $key)), 'is of the type '.get_debug_type($member).", which a tagged cell does not take: give it as the cell itself, or write its text with Cell::date('2024-01-31'), Cell::time, Cell::datetime or Cell::error");
            }
        }

        return OpJson::members($cell, $pointer);
    }

    /** Whether `$value` is of a class that {@see self::tagged()} writes as a tagged cell. */
    private static function isConverted(mixed $value): bool
    {
        return $value instanceof CalendarDate || $value instanceof TimeOfDay || $value instanceof CellError || $value instanceof \DateTimeInterface;
    }

    /** What is wrong with `$value`, an object or a resource that is no cell, and what to give in its place. */
    private static function whyNoCell(mixed $value): string
    {
        return match (true) {
            $value instanceof \DateInterval => 'is a DateInterval, which has no fixed length: give Cell::durationSeconds($end->getTimestamp() - $start->getTimestamp()) for the time between two instants, or Cell::duration(\'36:15:00\') for a fixed length',
            $value instanceof \BackedEnum => 'is of the enum '.$value::class.', which is no cell value: give its ->value',
            $value instanceof \UnitEnum => 'is of the enum '.$value::class.', which is no cell value',
            default => 'is of the type '.get_debug_type($value).', which is no cell value: a cell takes null, a string, a bool, an int, a float, a CalendarDate, a TimeOfDay, a DateTimeInterface, a CellError or a tagged cell',
        };
    }
}
