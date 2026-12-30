<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Reads what `xlsx-graft write --format json` ended with as a {@see Result}
 * (docs/sdk.md § Writing (`write`)). Exit status 0, 1 and 2 print a result, as
 * those of `verify` do; {@see CliReport} does the reading.
 *
 * @internal
 */
final class WriteReport
{
    /**
     * The value of the result is a {@see WriteOutput} when the CLI printed its
     * result, also one whose `ok` is false, which has no workbook. The one
     * exception is an ok result of a session in memory whose workbook cannot be
     * read: it becomes an `io` failure with no value. A result that does not
     * say what was written (its sheets, styles part and carried diagnostics)
     * is no result, as one with no `ok` is.
     *
     * @param int $status the exit status (-1 when a signal killed the CLI or its end could not be read)
     * @param int|null $signal the number of the signal that killed the CLI, or null
     * @param string $stdout what the CLI printed to stdout
     * @param string $stderr what the CLI printed to stderr, quoted in an `exit_status` message
     * @param string|false|null $workbook the bytes of the workbook written, false when they cannot be read, and
     *                                    null for a session that writes to a path of the caller
     * @param callable(list<Diagnostic>): ?WriteOutputStop $stop where the session stopped, told from the
     *                                                          `diagnostics` of the result
     *
     * @return Result<WriteOutput>
     */
    public static function read(int $status, ?int $signal, string $stdout, string $stderr, string|false|null $workbook, callable $stop): Result
    {
        $value = static fn(\stdClass $object): WriteOutput => new WriteOutput(
            CliJson::bool($object, 'ok') && $workbook !== false ? $workbook : null,
            array_map(self::sheet(...), CliJson::objects($object, 'sheets')),
            self::stylesPart(CliJson::nullableChild($object, 'stylesPart')),
            array_map(CliJson::diagnostic(...), CliJson::objects($object, 'carriedDiagnostics')),
            $stop(array_map(CliJson::diagnostic(...), CliJson::objects($object, 'diagnostics'))),
        );
        $result = CliReport::read($status, $signal, $stdout, $stderr, 2, $value, 'a boolean "ok" and the sheets, the styles part and the carried diagnostics of the workbook written');

        return $result->success && $workbook === false ? Result::failure($result->diagnostics, CliDiagnostic::workbookNotRead()) : $result;
    }

    /** The sheet that one record of `sheets` is. */
    private static function sheet(\stdClass $record): WriteOutputSheet
    {
        return new WriteOutputSheet(
            CliJson::string($record, 'name'),
            CliJson::bool($record, 'added'),
            CliJson::nullableInt($record, 'firstRow'),
            CliJson::nullableInt($record, 'lastRow'),
            CliJson::nullableString($record, 'rowsOp'),
        );
    }

    private static function stylesPart(?\stdClass $record): ?WriteOutputStylesPart
    {
        return $record === null ? null : new WriteOutputStylesPart(CliJson::int($record, 'cellFormats'), CliJson::int($record, 'cellFormatsAdded'));
    }
}
