<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Reads what `xlsx-graft write --format json` ended with as a {@see Result}
 * (docs/sdk.md § Writing (`write`)). Exit status 0, 1 and 2 print a result, as
 * those of `verify` do; {@see CliReport} does the reading.
 *
 * This version of the package fills only `workbook` in the value: it does not
 * read `sheets`, `stylesPart` and `carriedDiagnostics` from the JSON, and does
 * not work out `stop`.
 *
 * @internal
 */
final class WriteReport
{
    /**
     * The value of the result is a {@see WriteOutput} when the CLI printed its
     * result, also one whose `ok` is false, which has no workbook. The one
     * exception is an ok result of a session in memory whose workbook cannot be
     * read: it becomes an `io` failure with no value.
     *
     * @param int $status the exit status (-1 when a signal killed the CLI or its end could not be read)
     * @param int|null $signal the number of the signal that killed the CLI, or null
     * @param string $stdout what the CLI printed to stdout
     * @param string $stderr what the CLI printed to stderr, quoted in an `exit_status` message
     * @param string|false|null $workbook the bytes of the workbook written, false when they cannot be read, and
     *                                    null for a session that writes to a path of the caller
     *
     * @return Result<WriteOutput>
     */
    public static function read(int $status, ?int $signal, string $stdout, string $stderr, string|false|null $workbook): Result
    {
        $value = static fn(\stdClass $object): WriteOutput => new WriteOutput(CliJson::bool($object, 'ok') && $workbook !== false ? $workbook : null, [], null, [], null);
        $result = CliReport::read($status, $signal, $stdout, $stderr, 2, $value, 'a boolean "ok"');

        return $result->success && $workbook === false ? Result::failure($result->diagnostics, CliDiagnostic::workbookNotRead()) : $result;
    }
}
