<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * What the lines of one call of `rows`, `appendRows` or `replaceRows` have in
 * common; {@see RowsOpLines} adds the rows.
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
        array_is_list($columns) || throw OpJson::refused('/columns', OpJson::NOT_IN_ORDER.", but the columns are a list array with one array for each column, such as [['type' => 'date'], []]");
        $written = [];
        foreach ($columns as $i => $column) {
            $pointer = "/columns/{$i}";
            is_array($column) || throw OpJson::refused($pointer, 'is of the type '.get_debug_type($column).", but a column is an array such as ['type' => 'date'], [] for a column that declares nothing");
            $written[] = OpJson::named($column, $pointer);
        }

        return $head.',"columns":['.implode(',', $written).']';
    }
}
