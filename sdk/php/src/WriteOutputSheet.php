<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * One sheet of the workbook a write session wrote.
 *
 * `firstRow` and `lastRow` are the first and last row with a cell or a height
 * that the session wrote to the sheet, not the extent of the sheet. For a
 * sheet the session added they are the rows of the `rows` and `cell` ops; for
 * a sheet the workbook had, the rows of the `appendRows` and `replaceRows` ops
 * (the rows that `cell` and `rowHeight` ops write to such a sheet are not
 * counted). After `appendRows` the rows above `firstRow` are still in the
 * sheet, and after `appendRows` or `replaceRows`, `lastRow` is also the last
 * row of the sheet. Both are null when the session wrote no row that is
 * counted.
 */
final readonly class WriteOutputSheet
{
    /**
     * @internal the package makes it
     *
     * @param bool $added whether the session added the sheet
     * @param string|null $rowsOp `appendRows` or `replaceRows` when one of those ops named a sheet the
     *                            workbook had before the session, and null for every other sheet; null
     *                            does not mean the sheet is unchanged
     */
    public function __construct(
        public string $name,
        public bool $added,
        public ?int $firstRow,
        public ?int $lastRow,
        public ?string $rowsOp,
    ) {}
}
