<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * One run of `xlsx-graft verify`: the files it needs (the workbook's bytes
 * and the policy, each in a file in a directory only this user may enter),
 * the arguments, and the result, with the files and their directories
 * removed after the run however it ends.
 *
 * @internal
 */
final class VerifyRun
{
    /**
     * Verifies the workbook at `$path`.
     *
     * @param string|null $policy the policy as JSON, when there is one
     * @param list<string> $rules the arguments of the caller's rules (`--target=excel 2016`)
     * @param string $dir where the policy's file goes
     *
     * @return Result<null>
     *
     * @throws CliNotFoundException when the CLI cannot be run
     * @throws ClosedException in a process that a signal handler forks while the call waits for the CLI
     */
    public static function path(string $cli, ?string $policy, string $path, array $rules, string $dir): Result
    {
        $problem = CliPath::problem($path);
        if ($problem !== null) {
            return Result::failure([], $problem);
        }

        return self::run($cli, $policy, $rules, $dir, $path, null);
    }

    /**
     * Verifies the workbook whose bytes `$data` holds, written to a file of
     * its own in `$dir`.
     *
     * @param string|null $policy the policy as JSON, when there is one
     * @param list<string> $rules the arguments of the caller's rules
     *
     * @return Result<null>
     *
     * @throws CliNotFoundException when the CLI cannot be run
     * @throws ClosedException in a process that a signal handler forks while the call waits for the CLI
     */
    public static function bytes(string $cli, ?string $policy, string $data, array $rules, string $dir): Result
    {
        return self::run($cli, $policy, $rules, $dir, '', $data);
    }

    /**
     * @param list<string> $rules
     *
     * @return Result<null>
     */
    private static function run(string $cli, ?string $policy, array $rules, string $dir, string $path, ?string $data): Result
    {
        return UserHandlers::aside(static function () use ($cli, $policy, $rules, $dir, $path, $data): Result {
            foreach ($rules as $rule) {
                if (str_contains($rule, "\0")) {
                    return Result::failure([], CliDiagnostic::nulIn('an argument'));
                }
            }
            $staged = [];
            try {
                if ($data !== null) {
                    try {
                        $staged[] = $workbook = TemporaryFile::write($dir, '.xlsx', $data);
                        $path = $workbook->path;
                    } catch (\RuntimeException $e) {
                        return Result::failure([], CliDiagnostic::notWritten('the workbook', $e));
                    }
                }
                $arguments = ['verify', '--format', 'json'];
                if ($policy !== null) {
                    try {
                        $staged[] = $file = TemporaryFile::write($dir, '.json', $policy);
                    } catch (\RuntimeException $e) {
                        return Result::failure([], CliDiagnostic::notWritten('the policy', $e));
                    }
                    $arguments[] = "--policy={$file->path}";
                }
                [$status, $signal, $stdout, $stderr] = CliProcess::run($cli, [...$arguments, ...$rules, '--', $path]);

                return VerifyReport::read($status, $signal, $stdout, $stderr);
            } finally {
                foreach ($staged as $file) {
                    $file->remove();
                }
            }
        });
    }
}
