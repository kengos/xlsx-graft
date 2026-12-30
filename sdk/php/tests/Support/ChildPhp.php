<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

use XlsxGraft\CliProcess;

/**
 * Runs PHP code in a PHP process of its own, for what a test cannot do in the
 * PHP that runs the suite: exit(), a fatal error, a signal handler, a fork, a
 * disabled function, and a temporary directory of the test's own.
 */
final class ChildPhp
{
    /**
     * Runs `$code` with `$temp` as the system's temporary directory, the
     * package loaded, and `$arguments` in `$argv` from index 1.
     *
     * @param list<string> $arguments
     * @param string $disabled the PHP functions to disable, as `disable_functions` takes them
     *
     * @return array{int, string, string} the exit status, stdout and stderr
     */
    public static function run(string $temp, string $code, array $arguments = [], string $disabled = ''): array
    {
        $autoload = var_export(Engine::PACKAGE_ROOT.'/vendor/autoload.php', true);
        $options = ['-d', "sys_temp_dir={$temp}", '-d', 'display_errors=stderr', '-d', "disable_functions={$disabled}", '-r', "require {$autoload}; {$code}", '--'];
        [$status, , $stdout, $stderr] = CliProcess::run(PHP_BINARY, [...$options, ...$arguments]);

        return [$status, $stdout, $stderr];
    }
}
