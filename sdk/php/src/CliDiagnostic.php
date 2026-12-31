<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The diagnostics this package makes itself: for a CLI run that did not give
 * a result (docs/sdk.md § Running the CLI), for a call that stopped before the
 * CLI was run, for a cell the read cannot give, and for a workbook the CLI
 * wrote that cannot be read.
 *
 * The codes are provisional, as the other SDKs' status codes are: the engine's
 * own diagnostics replace them once the CLI reports some.
 *
 * @internal
 */
final class CliDiagnostic
{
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

    /**
     * The CLI exited with a status other than 0, a signal killed it, or its end
     * could not be read. The detail has the whole of stderr.
     */
    public static function exitStatus(int $status, ?int $signal, string $stderr): Diagnostic
    {
        $reason = match (true) {
            $signal !== null => "the CLI was killed by signal {$signal}",
            CliEnd::unread($status, $signal) => "the CLI's exit status could not be read (the application ignores SIGCHLD, or waits for its child processes itself)",
            default => "the CLI exited with status {$status}",
        };

        // The white space at the ends of stderr is no part of it, such as the line feed it ends with.
        $whole = Quoted::whole(trim($stderr, " \t\n\v\f\r"));

        return self::told('exit_status', self::quoting($reason, $stderr), self::followed($reason, $whole));
    }

    /**
     * The CLI exited with 0, but printed no JSON object with `$expected`, what
     * the call reads from it (`a string "version"`). What it printed may hold
     * the workbook's words, so there is no detail.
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
        return self::saying('io', $why->getMessage(), static fn(string $why): string => "{$what} could not be written to a temporary file ({$why})");
    }

    /** The CLI said that it wrote the workbook, but its temporary file cannot be read. */
    public static function workbookNotRead(): Diagnostic
    {
        return new Diagnostic('io', 'the workbook could not be read from the temporary file the CLI wrote it to');
    }

    /**
     * A diagnostic whose message is the sentence `$say` makes of `$text`, the
     * caller's or the operating system's: of `$text` as {@see Quoted} writes
     * it, and in the detail of all of it, when that is another sentence.
     *
     * @param callable(string): string $say
     */
    public static function saying(string $code, string $text, callable $say): Diagnostic
    {
        return self::told($code, $say(Quoted::of($text)), $say(Quoted::whole($text)));
    }

    /** `$diagnostic`, saying that it is of the row `$number`. */
    public static function ofRow(int $number, Diagnostic $diagnostic): Diagnostic
    {
        $row = "row {$number}: ";

        return new Diagnostic($diagnostic->code, $row.$diagnostic->message, detail: $diagnostic->detail === null ? null : $row.$diagnostic->detail);
    }

    /** A diagnostic that says `$message`, and has `$whole`, what it would say with nothing cut, as its detail when that is another text. */
    private static function told(string $code, string $message, string $whole): Diagnostic
    {
        return new Diagnostic($code, $message, detail: $whole === $message ? null : $whole);
    }

    /**
     * `$reason`, followed by the start of `$output` as {@see Quoted} writes it,
     * when there is any. The spaces at its ends are removed before the cut, so
     * they take none of the characters quoted.
     */
    private static function quoting(string $reason, string $output): string
    {
        return self::followed($reason, Quoted::cut(trim(Quoted::oneLine($output))));
    }

    /** `$reason`, followed by `$text` when that is not empty. */
    private static function followed(string $reason, string $text): string
    {
        return $text === '' ? $reason : "{$reason}: {$text}";
    }
}
