<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Reads what a CLI command that prints one JSON object of its result
 * (`--format json`) ended with as a {@see Result}. The commands differ in the
 * exit statuses that print the object and in the value read from it.
 *
 * @internal
 */
final class CliReport
{
    /**
     * A run that a signal killed, or whose exit status is not from 0 to
     * `$last`, fails with `exit_status`. With any other exit status, and in a
     * run whose end could not be read ({@see CliEnd::unread()}), the CLI
     * prints the JSON object of the result: the result is successful when the
     * object's `ok` is true, and has the object's `error` only when `ok` is
     * false. Its value is set also when `ok` is false. Output that is not such
     * an object fails with `invalid_output` when the exit status is 0, and with
     * `exit_status` otherwise (the CLI ended with no result, or its
     * command-line parser refused an argument this package built and printed
     * nothing to stdout).
     *
     * @template V
     *
     * @param int $status the exit status (-1 when a signal killed the CLI or its end could not be read)
     * @param int|null $signal the number of the signal that killed the CLI, or null
     * @param string $stdout what the CLI printed to stdout
     * @param string $stderr what the CLI printed to stderr, quoted in an `exit_status` message
     * @param int $last the highest exit status that prints a result
     * @param callable(\stdClass): V $value reads the object into the value
     * @param string $expected what the object must hold, quoted in an `invalid_output` message
     *
     * @return Result<V>
     */
    public static function read(int $status, ?int $signal, string $stdout, string $stderr, int $last, callable $value, string $expected): Result
    {
        if (!CliEnd::mayHoldResult($status, $signal, $last)) {
            return Result::failure([], CliDiagnostic::exitStatus($status, $signal, $stderr));
        }
        try {
            $object = CliJson::object($stdout);
            [$error, $records] = CliJson::report($object);
            $ok = CliJson::bool($object, 'ok');
            $read = $value($object);
        } catch (\UnexpectedValueException) {
            return Result::failure([], $status === 0
                ? CliDiagnostic::invalidOutput($expected, trim($stdout))
                : CliDiagnostic::exitStatus($status, null, $stderr));
        }
        $diagnostics = array_column($records, 1);

        return $ok ? Result::ok($read, $diagnostics) : Result::failure($diagnostics, $error, $read);
    }
}
