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
     * Whether the end could not be read: PHP gives the status -1 and no signal
     * when the system, or the application, waited for the CLI first (an
     * application that ignores SIGCHLD, or waits for its child processes
     * itself).
     */
    public static function unread(int $status, ?int $signal): bool
    {
        return $status === -1 && $signal === null;
    }

    /**
     * Whether a CLI that ended so may have printed its result: it exited with
     * a status from 0 to `$last`, or its end could not be read. The caller
     * then reads stdout, and takes the result only when it is the whole JSON
     * the command prints: the engine prints it after all its work.
     *
     * @param int $status the exit status (-1 when a signal killed the CLI or its end could not be read)
     * @param int|null $signal the number of the signal that killed the CLI, or null
     * @param int $last the highest exit status that prints a result
     */
    public static function mayHoldResult(int $status, ?int $signal, int $last): bool
    {
        return self::unread($status, $signal) || ($signal === null && $status >= 0 && $status <= $last);
    }
}
