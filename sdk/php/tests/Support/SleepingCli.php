<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/**
 * A fake CLI that does not end by itself within a test: it writes its process
 * id to a file, runs shell commands, and becomes `sleep 10`.
 */
final class SleepingCli
{
    /** Shell commands that send SIGALRM to the PHP that started the CLI. */
    public const SIGNAL = 'kill -ALRM $PPID;';

    /** The CLI in `$dir`, which runs the shell commands `$first` before it sleeps. */
    public static function make(string $dir, string $first = self::SIGNAL): string
    {
        return Engine::fakeCli($dir, 'echo $$ > "$(dirname "$0")/pid"; '.$first.' exec sleep 10');
    }

    /**
     * Whether the CLI in `$dir` still runs. It looks for up to two seconds, as
     * a process that the script started, whose command line may hold the path
     * of the script too, can end a moment after the script was killed.
     */
    public static function runs(string $dir): bool
    {
        for ($end = hrtime(true) + 2e9; self::found($dir); usleep(10_000)) {
            if (hrtime(true) > $end) {
                return true;
            }
        }

        return false;
    }

    /** Whether the CLI in `$dir` is there as the script, or as the `sleep` it became, which has the same process id. */
    private static function found(string $dir): bool
    {
        if (Processes::withArgument("{$dir}/xlsx-graft") !== []) {
            return true;
        }
        // There is no file, or an empty one, when the CLI was killed before it wrote its id.
        $id = trim((string) @file_get_contents("{$dir}/pid"));

        return $id !== '' && file_exists("/proc/{$id}");
    }
}
