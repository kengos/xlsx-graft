<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Where a line of a write session comes from.
 *
 * @internal
 */
final readonly class LineOrigin
{
    /**
     * @param int|null $call the number of the call of an op method that wrote the line; null for a line no call wrote
     * @param int|null $firstItem which element of the rows given to that call the first row of the line is, from 0;
     *                            0 for a line of a row method that holds no row, null for a line of no row method
     */
    public function __construct(
        public ?int $call,
        public ?int $firstItem,
    ) {}
}
