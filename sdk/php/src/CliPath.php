<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Says whether a path of the caller can go to the CLI as an argument.
 *
 * @internal
 */
final class CliPath
{
    /** Why `$path` cannot be an argument of the CLI (it holds a NUL), or null. */
    public static function problem(string $path): ?Diagnostic
    {
        return str_contains($path, "\0") ? CliDiagnostic::nulIn('a path') : null;
    }
}
