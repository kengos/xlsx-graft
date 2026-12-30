<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Reads what `xlsx-graft verify --format json` ended with as a {@see Result}
 * (docs/sdk.md § Verifying (`verify`)). A verify has no value, and its exit
 * status 2 prints a result as 0 and 1 do; {@see CliReport} does the reading.
 *
 * @internal
 */
final class VerifyReport
{
    /**
     * A signal, or an exit status other than 0, 1 and 2, is `exit_status`. Exit
     * 0, 1 and 2 print the JSON object of the result: it is the result,
     * successful when its `ok` is true, its `error` only when `ok` is false.
     * Output that is no such object is `invalid_output` with exit 0 and
     * `exit_status` with exit 1 and 2 (the CLI ending with no result, or the
     * CLI's command-line parser refusing an argument this package built, with
     * nothing on stdout). When the end could not be read ({@see CliEnd::unread()}),
     * the object is the result, and output that is no such object is
     * `exit_status`.
     *
     * @param int $status the exit status (-1 when a signal killed the CLI or its end could not be read)
     * @param int|null $signal the number of the signal that killed the CLI, or null
     * @param string $stdout what the CLI printed to stdout
     * @param string $stderr what the CLI printed to stderr, quoted in an `exit_status` message
     *
     * @return Result<null>
     */
    public static function read(int $status, ?int $signal, string $stdout, string $stderr): Result
    {
        return CliReport::read($status, $signal, $stdout, $stderr, 2, static fn(\stdClass $object): null => null, 'a boolean "ok"');
    }
}
