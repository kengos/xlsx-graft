<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * PHP bindings for xlsx-graft, an engine that reads, verifies, creates and
 * edits xlsx workbooks.
 *
 * The engine is its CLI, run as a subprocess; nothing here reimplements it.
 * Calls return a {@see Result} rather than throwing. What throws is a
 * {@see CalendarDate} or a {@see TimeOfDay} made with a part outside its range
 * (`InvalidArgumentException`), a setup with no runnable CLI in it
 * ({@see CliNotFoundException}), a policy given to {@see Verifier} or
 * {@see Writer} that cannot be written as JSON or has two keys that are the
 * same in camelCase, and a rule that is not a string
 * (`InvalidArgumentException`), and a run of the CLI used in a process forked
 * from the one that started it ({@see ClosedException}). Rows are read with {@see XlsxReader} and
 * workbooks verified with {@see Verifier}.
 *
 * ```php
 * $result = XlsxGraft::version();
 * if ($result->success) {
 *     echo $result->value;
 * }
 * ```
 */
final class XlsxGraft
{
    /**
     * The engine's version, such as `"0.0.0"`, on success.
     *
     * @param string|null $cli the CLI's path, used when `XLSX_GRAFT_CLI` is not set
     *
     * @return Result<string>
     *
     * @throws CliNotFoundException when no CLI is found or it cannot be run
     * @throws ClosedException in a process that a signal handler forks while the call waits for the CLI
     */
    public static function version(?string $cli = null): Result
    {
        return VersionCall::call(Cli::find($cli, Cli::environment()));
    }
}
