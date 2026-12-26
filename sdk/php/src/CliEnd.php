<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * What the end of a CLI run says about its output (docs/sdk.md § Running the
 * CLI).
 *
 * @internal
 */
final class CliEnd
{
    /**
     * Whether a CLI that ended so may have printed its result: it exited with
     * a status from 0 to `$last`. The caller then reads stdout, and takes the
     * result only when it is the whole JSON the command prints.
     *
     * @param int $status the exit status (-1 when killed by a signal)
     * @param int|null $signal the number of the signal that killed the CLI, null when it exited
     * @param int $last the highest exit status that prints a result
     */
    public static function mayHoldResult(int $status, ?int $signal, int $last): bool
    {
        return $signal === null && $status >= 0 && $status <= $last;
    }
}
