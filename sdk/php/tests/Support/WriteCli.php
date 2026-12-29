<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

use XlsxGraft\Cli;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * A fake CLI for the write tests. It keeps its arguments and everything it
 * reads from its standard input in files, prints a result, and exits.
 */
final class WriteCli
{
    /** The result of a session that is ok, as `xlsx-graft write --format json` prints it. */
    public const OK = '{"ok":true,"failOn":"error","counts":{"error":0,"warn":0,"notice":0},"carriedCounts":{"error":0,"warn":0,"notice":0},"error":null,"diagnostics":[],"carriedDiagnostics":[],"stylesPart":null,"sheets":[]}';

    /**
     * A CLI in `$dir` that records its arguments and its standard input, runs
     * the shell commands `$then`, and prints {@see self::OK}.
     */
    public static function recording(string $dir, string $then = ''): string
    {
        return Engine::fakeCli($dir, 'here=$(dirname "$0"); printf "%s\n" "$@" > "$here/args"; cat > "$here/ops"; '.$then.' echo '.escapeshellarg(self::OK));
    }

    /** @return list<string> the arguments the recording CLI in `$dir` was started with */
    public static function arguments(string $dir): array
    {
        return explode("\n", substr((string) file_get_contents("{$dir}/args"), 0, -1));
    }

    /**
     * The lines the recording CLI in `$dir` read from its standard input,
     * without the lines of spaces alone.
     *
     * @return list<string>
     */
    public static function ops(string $dir): array
    {
        $lines = explode("\n", (string) file_get_contents("{$dir}/ops"));

        return array_values(array_filter($lines, static fn(string $line): bool => trim($line, ' ') !== ''));
    }

    /**
     * The lines a session of `create` sends for the ops `$build` writes, the
     * `create` and the `save` op included, as {@see self::ops()} gives them.
     *
     * @param callable(WriteSession): mixed $build
     *
     * @return list<string>
     */
    public static function sent(callable $build): array
    {
        $cli = Engine::cli();
        $dir = Engine::tempDir();
        putenv(Cli::ENV_VAR.'=');
        try {
            (new Writer(cli: self::recording($dir)))->create('out.xlsx', $build);

            return self::ops($dir);
        } finally {
            putenv(Cli::ENV_VAR."={$cli}");
            Engine::removeDir($dir);
        }
    }
}
