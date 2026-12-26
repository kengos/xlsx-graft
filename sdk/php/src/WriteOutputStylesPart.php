<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The count of the cell formats in the styles part of the workbook a write
 * session wrote.
 */
final readonly class WriteOutputStylesPart
{
    /**
     * @internal the package makes it
     *
     * @param int $cellFormats how many cell formats the part has; 0 for a workbook with no styles part
     * @param int $cellFormatsAdded `cellFormats` less the number the workbook had before the session
     */
    public function __construct(
        public int $cellFormats,
        public int $cellFormatsAdded,
    ) {}
}
