<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Opens a workbook to read its sheets' rows, through the engine's CLI.
 *
 * ```php
 * $result = XlsxReader::open('book.xlsx', function (Book $book): int {
 *     $count = 0;
 *     foreach ($book->sheet('Data')->rows() as $row) {
 *         echo $row->number, ': ', json_encode($row->values), "\n";
 *         $count++;
 *     }
 *
 *     return $count;
 * }, timezone: 'Asia/Tokyo');
 * foreach ($result->diagnostics as $d) {
 *     fwrite(STDERR, "{$d->severity} {$d->code}: {$d->message}\n");
 * }
 * ```
 */
final class XlsxReader
{
    /**
     * Opens the workbook at `$path`, hands it to `$read` as a {@see Book},
     * and closes it when `$read` returns, however it returns. An exception
     * `$read` throws is the caller's: it propagates, the book closed first.
     *
     * The result's value is what `$read` returned, on success. It fails
     * with `error` set when the workbook or a sheet asked for is refused, or
     * the CLI fails (a file that cannot be opened is one: `exit_status`,
     * quoting why); and without, when a problem stopped a sheet's rows, its
     * diagnostic an error. A path that is empty or holds a NUL is
     * `invalid_arg`, and `$read` is not called.
     *
     * @template T
     *
     * @param callable(Book): T $read
     * @param string|\DateTimeZone $timezone the zone a date-time cell is read in: the workbook's are wall-clock times with no zone
     * @param string|null $cli the CLI's path, used when `XLSX_GRAFT_CLI` is not set
     *
     * @return Result<T>
     *
     * @throws CliNotFoundException when no CLI is found or it cannot be run
     * @throws \DateInvalidTimeZoneException for a zone PHP does not know, its message on one line and cut, PHP's own exception its previous
     * @throws ClosedException when `$read` lets the one of {@see Book} or {@see Sheet::rows()} pass
     * @throws \Throwable the exception that `$read` threw, the same instance
     */
    public static function open(string $path, callable $read, string|\DateTimeZone $timezone = 'UTC', ?string $cli = null): Result
    {
        $zone = self::zone($timezone);
        $problem = CliPath::problem($path);
        if ($problem !== null) {
            return Result::failure([], $problem);
        }

        return self::reading(new BookCore(Cli::find($cli, Cli::environment()), $path, $zone), $read);
    }

    /**
     * As {@see self::open()}, the workbook being the bytes of `$data`,
     * written to a temporary file of the book's own (the CLI reads a path),
     * which is removed when the book closes. A file that cannot be written
     * is `io`, and `$read` is not called.
     *
     * Only the process that called this method removes the file. It does so when
     * its `$read` returns, so a process forked in `$read` that reads the book
     * is to be waited for there.
     *
     * @template T
     *
     * @param callable(Book): T $read
     *
     * @return Result<T>
     *
     * @throws CliNotFoundException when no CLI is found or it cannot be run
     * @throws \DateInvalidTimeZoneException for a zone PHP does not know, its message on one line and cut, PHP's own exception its previous
     * @throws ClosedException when `$read` lets the one of {@see Book} or {@see Sheet::rows()} pass
     * @throws \Throwable the exception that `$read` threw, the same instance
     */
    public static function openBytes(string $data, callable $read, string|\DateTimeZone $timezone = 'UTC', ?string $cli = null): Result
    {
        $zone = self::zone($timezone);

        return self::reading(new BookCore(Cli::find($cli, Cli::environment()), '', $zone), $read, $data);
    }

    /**
     * @template T
     *
     * @param callable(Book): T $read
     * @param string|null $data the workbook's bytes, for a book that has no path
     *
     * @return Result<T>
     */
    private static function reading(BookCore $core, callable $read, ?string $data = null): Result
    {
        try {
            $problem = $data === null ? null : $core->stage($data, sys_get_temp_dir());

            return $problem === null ? $core->result($read(new Book($core))) : Result::failure([], $problem);
        } finally {
            try {
                $core->close();
            } finally {
                // Again, for an exception of a signal handler that came before the first call held the signals.
                $core->close();
            }
        }
    }

    private static function zone(string|\DateTimeZone $timezone): Zone
    {
        if ($timezone instanceof \DateTimeZone) {
            return new Zone($timezone);
        }
        try {
            return new Zone(new \DateTimeZone($timezone));
        } catch (\DateInvalidTimeZoneException $e) {
            // PHP's message holds the whole of the text given.
            throw new \DateInvalidTimeZoneException(Quoted::of($e->getMessage()), $e->getCode(), $e);
        }
    }
}
