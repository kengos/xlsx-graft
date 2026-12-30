<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The value of the {@see Result} of a write session ({@see Writer}), of a
 * failed one too. A result that is not successful has no workbook, sheet or
 * styles part.
 */
final readonly class WriteOutput
{
    /**
     * @internal the package makes it
     *
     * @param string|null $workbook the bytes of the workbook that `createBytes` or `openBytes` wrote, when the
     *                              result is successful; null for `create` and `open`, which write a file, and
     *                              for a result that failed
     * @param list<WriteOutputSheet> $sheets the sheets of the workbook written, in its order
     * @param WriteOutputStylesPart|null $stylesPart the styles part of the workbook written
     * @param list<Diagnostic> $carriedDiagnostics the findings of the workbook written that the input workbook had
     *                                             too; empty when the workbook written was not verified
     * @param WriteOutputStop|null $stop the call of `build` that wrote the op the engine stopped the session at;
     *                                   null when the session did not stop at such an op, and when the write that
     *                                   sent the op succeeded all the same (a pipe to the CLI that holds more than
     *                                   64 KiB)
     */
    public function __construct(
        public ?string $workbook,
        public array $sheets,
        public ?WriteOutputStylesPart $stylesPart,
        public array $carriedDiagnostics,
        public ?WriteOutputStop $stop,
    ) {}
}
