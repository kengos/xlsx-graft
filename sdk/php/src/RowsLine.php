<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The line of one op of rows.
 *
 * @internal
 */
final readonly class RowsLine
{
    /**
     * @param string $json the line, without a line break
     * @param int $firstItem which element of the rows of the call the first row of the line is, from 0;
     *                       0 for a line that holds no row
     */
    public function __construct(
        public string $json,
        public int $firstItem,
    ) {}
}
