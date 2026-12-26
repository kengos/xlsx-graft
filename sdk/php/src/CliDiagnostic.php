<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The diagnostics this package makes itself: for a CLI run that did not give
 * a result (docs/sdk.md § Running the CLI), for a call that stopped before the
 * CLI was run, and for a workbook the CLI wrote that cannot be read.
 *
 * The codes are provisional, as the other SDKs' status codes are: the engine's
 * own diagnostics replace them once the CLI reports some.
 *
 * @internal
 */
final class CliDiagnostic
{
    /** How much of the CLI's output a message quotes, in characters. */
    public const LIMIT = 200;

    /**
     * A run without the result the call reads: `invalid_output` when the CLI
     * exited with 0, and `exit_status` when it ended any other way.
     */
    public static function noResult(int $status, ?int $signal, string $expected, string $stdout, string $stderr): Diagnostic
    {
        return $status === 0 && $signal === null
            ? self::invalidOutput($expected, $stdout)
            : self::exitStatus($status, $signal, $stderr);
    }

    /** The CLI exited with a status other than 0, a signal killed it, or its end could not be read. */
    public static function exitStatus(int $status, ?int $signal, string $stderr): Diagnostic
    {
        $reason = match (true) {
            $signal !== null => "the CLI was killed by signal {$signal}",
            CliEnd::unread($status, $signal) => "the CLI's exit status could not be read (an application that ignores SIGCHLD, or waits for its child processes itself, takes it)",
            default => "the CLI exited with status {$status}",
        };

        return new Diagnostic('exit_status', self::quoting($reason, $stderr));
    }

    /**
     * The CLI exited with 0, but printed no JSON object with `$expected`, what
     * the call reads from it (`a string "version"`).
     */
    public static function invalidOutput(string $expected, string $stdout): Diagnostic
    {
        return new Diagnostic('invalid_output', self::quoting("the CLI printed no JSON object with {$expected}", $stdout));
    }

    /** A path, which goes to the CLI as an argument, is empty: the CLI refuses it as an argument without a value. */
    public static function emptyPath(): Diagnostic
    {
        return new Diagnostic('invalid_arg', 'a path must not be empty');
    }

    /** `$what` (`a path`), which goes to the CLI as an argument, holds a NUL. */
    public static function nulIn(string $what): Diagnostic
    {
        return new Diagnostic('invalid_arg', "{$what} must not hold a NUL");
    }

    /** `$what` (`the workbook`) could not be written to a temporary file, for the reason `$why` gives. */
    public static function notWritten(string $what, \RuntimeException $why): Diagnostic
    {
        return new Diagnostic('io', "{$what} could not be written to a temporary file ({$why->getMessage()})");
    }

    /** The CLI said that it wrote the workbook, but its temporary file cannot be read. */
    public static function workbookNotRead(): Diagnostic
    {
        return new Diagnostic('io', 'the workbook could not be read from the temporary file the CLI wrote it to');
    }

    /**
     * `$reason`, followed by the start of `$output` when there is any.
     *
     * Control characters and line or paragraph separators become spaces, so
     * the quote stays on one line, and
     * output that is not UTF-8 keeps its printable ASCII alone. The cut is in
     * characters, never through one.
     */
    private static function quoting(string $reason, string $output): string
    {
        $text = trim(preg_replace('/[\p{C}\p{Zl}\p{Zp}]+/u', ' ', $output) ?? (string) preg_replace('/[^\x20-\x7e]+/', ' ', $output));
        if ($text === '') {
            return $reason;
        }

        $cut = preg_match('/^.{'.self::LIMIT.'}(?=.)/su', $text, $head) === 1 ? $head[0].'...' : $text;

        return "{$reason}: {$cut}";
    }
}
