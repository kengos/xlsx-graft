<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The value of the {@see Result} of a write session ({@see Writer}), of a
 * failed one too.
 *
 * This version of the package fills only `workbook`: `sheets` and
 * `carriedDiagnostics` are always empty, and `stylesPart` and `stop` are
 * always null.
 */
final readonly class WriteOutput
{
    /**
     * @internal the package makes it
     *
     * @param string|null $workbook the bytes of the workbook that `createBytes` or `openBytes` wrote, when the
     *                              result is successful; null for `create` and `open`, which write a file, and
     *                              for a result that failed
     * @param list<WriteOutputSheet> $sheets the sheets of the workbook written, in its order (not filled in this version)
     * @param WriteOutputStylesPart|null $stylesPart the styles part of the workbook written (not filled in this version)
     * @param list<Diagnostic> $carriedDiagnostics the findings of the workbook written that the input workbook had
     *                                             too (not filled in this version)
     * @param WriteOutputStop|null $stop where the engine stopped the session (not filled in this version)
     */
    public function __construct(
        public ?string $workbook,
        public array $sheets,
        public ?WriteOutputStylesPart $stylesPart,
        public array $carriedDiagnostics,
        public ?WriteOutputStop $stop,
    ) {}
}
