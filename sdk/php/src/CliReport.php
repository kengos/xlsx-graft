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
     * A signal, or an exit status outside 0 to `$last`, is `exit_status`. Exit
     * 0 to `$last` print the JSON object of the result: it is the result,
     * successful when its `ok` is true, its `error` only when `ok` is false.
     * Its value is set also when `ok` is false. Output that is no such object
     * is `invalid_output` with exit 0 and `exit_status` with any other (the CLI
     * ending with no result, or the CLI's command-line parser refusing an
     * argument this package built, with nothing on stdout).
     *
     * @template V
     *
     * @param int $status the exit status (-1 when killed by a signal)
     * @param int|null $signal the number of the signal that killed the CLI, null when it exited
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
        if ($signal !== null || $status < 0 || $status > $last) {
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
