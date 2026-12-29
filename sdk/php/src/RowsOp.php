<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The line of a `rows`, `appendRows` or `replaceRows` op.
 *
 * @internal
 */
final class RowsOp
{
    /**
     * The line of the op `$op` on `$sheet` up to its rows: the keys `op`,
     * `sheet` and, unless it is null, `columns`, without the closing brace.
     *
     * Of `$columns` only its shape is checked. A list array with a gap would
     * give the columns after the gap to other columns, which the engine cannot
     * tell; what a column holds is left to the engine.
     *
     * @param array<mixed>|null $columns
     *
     * @throws \InvalidArgumentException for `$columns` that are not a list array, a column that is not an array, and
     *                                   as {@see OpLine::head()} and {@see OpJson::named()} do
     */
    public static function head(string $op, string $sheet, ?array $columns): string
    {
        $head = OpLine::head($op, ['sheet' => $sheet]);
        if ($columns === null) {
            return $head;
        }
        array_is_list($columns) || throw OpJson::refused('/columns', "is an array whose keys are not 0, 1, 2 and so on in order, but the columns are a list array with one array for each column, such as [['type' => 'date'], []]");
        $written = [];
        foreach ($columns as $i => $column) {
            $pointer = "/columns/{$i}";
            is_array($column) || throw OpJson::refused($pointer, 'is of the type '.get_debug_type($column).", but a column is an array such as ['type' => 'date'], [] for a column that declares nothing");
            $written[] = OpJson::named($column, $pointer);
        }

        return $head.',"columns":['.implode(',', $written).']';
    }

    /**
     * The whole line that starts with `$head` and has all of `$rows`. It reads
     * `$rows`, which runs code of the caller when they are a generator, so it
     * is not to be called in {@see UserHandlers::aside()}. The keys of `$rows`
     * are not used.
     *
     * @param string $head as {@see self::head()} returns it
     * @param iterable<mixed> $rows
     *
     * @throws \InvalidArgumentException as {@see RowJson::text()} does
     * @throws \Throwable what reading `$rows` throws
     */
    public static function line(string $head, iterable $rows): string
    {
        $written = [];
        foreach ($rows as $row) {
            $written[] = RowJson::text($row, count($written));
        }

        return $head.',"rows":['.implode(',', $written).']}';
    }
}
