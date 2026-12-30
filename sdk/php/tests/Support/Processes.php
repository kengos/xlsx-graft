<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/** The processes that run on the machine of the tests, which is Linux. */
final class Processes
{
    /** @return list<string> the command line of each process that has `$text` in it */
    public static function withArgument(string $text): array
    {
        $found = [];
        foreach (glob('/proc/[0-9]*/cmdline') ?: [] as $file) {
            // A process that ended after the glob has no file any more.
            $command = @file_get_contents($file);
            if ($command !== false && str_contains($command, $text)) {
                $found[] = strtr($command, "\0", ' ');
            }
        }

        return $found;
    }
}
