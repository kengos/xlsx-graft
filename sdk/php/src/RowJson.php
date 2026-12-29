<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes one row of a `rows`, `appendRows` or `replaceRows` op as JSON.
 *
 * @internal
 */
final class RowJson
{
    private const NOT_IN_ORDER = 'is an array whose keys are not 0, 1, 2 and so on in order';

    /**
     * `$row`, a list array of cells or an array with `cells`, as JSON. The
     * keys of an array with `cells` are written in camelCase and in their
     * order; what they are is left to the engine.
     *
     * @param int $index where the row is in the rows the caller gave, from 0, for the message of the exception
     *
     * @throws \InvalidArgumentException for a value that is no row, for `cells` that are not a list array or null,
     *                                   as {@see CellJson::of()} for a cell and as {@see OpJson::named()} for the
     *                                   other keys
     */
    public static function text(mixed $row, int $index): string
    {
        $pointer = "/rows/{$index}";
        is_array($row) || throw OpJson::refused($pointer, self::whyNoArray($row));
        if (array_is_list($row)) {
            return '{"cells":'.self::cells($row, $pointer).'}';
        }
        array_key_exists('cells', $row) || throw OpJson::refused($pointer, self::whyNoCells($row));
        $cells = $row['cells'];
        $row['cells'] = null;
        $written = $cells === null ? null : self::cells($cells, $pointer);
        $members = OpJson::members($row, $pointer);
        if ($written !== null) {
            $members['cells'] = "\"cells\":{$written}";
        }

        return '{'.implode(',', $members).'}';
    }

    private static function cells(mixed $cells, string $pointer): string
    {
        $parent = "{$pointer}/cells";
        if (!is_array($cells) || !array_is_list($cells)) {
            $what = is_array($cells) ? self::NOT_IN_ORDER : 'is of the type '.get_debug_type($cells);

            throw OpJson::refused($parent, "{$what}, but the cells of a row are a list array, [] for a row with no cell");
        }
        $written = [];
        foreach ($cells as $column => $value) {
            $written[] = CellJson::of($value, $parent, $column);
        }

        return '['.implode(',', $written).']';
    }

    private static function whyNoArray(mixed $row): string
    {
        return match (true) {
            $row instanceof Row => 'is a '.Row::class.', a row that was read, which is not written as it is: give $row->values',
            get_debug_type($row) === \stdClass::class => 'is of the type stdClass, which is no row: decode the JSON with json_decode($json, true)',
            default => 'is of the type '.get_debug_type($row).', which is no row: a row is a list array of cells, or an array with "cells"',
        };
    }

    /**
     * What is wrong with `$row`, which is not a list array and has no `cells`.
     *
     * @param array<mixed> $row
     */
    private static function whyNoCells(array $row): string
    {
        $names = count(array_filter(array_keys($row), is_string(...)));

        return match ($names) {
            0 => self::NOT_IN_ORDER.', which is no row: put null where a cell is empty, and sort the keys with ksort($row) when they were set out of order; array_values() would move the cells to other columns',
            count($row) => 'is an array with string keys and no "cells", which is no row: give array_values($row), or fetch with PDO::FETCH_NUM, for the cells in order; a row that gives its number or its height is [\'row\' => 5, \'cells\' => [...]]',
            default => 'is an array with both integer and string keys, which is no row: give the cells alone as a list (PDO::FETCH_NUM, not PDO::FETCH_BOTH)',
        };
    }
}
