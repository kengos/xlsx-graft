<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Checks what the `build` of a write session returned.
 *
 * @internal
 */
final class WriteBuild
{
    /**
     * Refuses a return value that shows that `build` has not written its ops
     * yet: a generator, whose body has not run, and an object with a `then`
     * method (a promise), whose work may not be done. Any other value is
     * ignored.
     *
     * @param string $entry the method of {@see Writer} that called `build`, quoted in the exception
     *
     * @throws \InvalidArgumentException for a generator or an object with a `then` method
     */
    public static function check(mixed $returned, string $entry): void
    {
        if ($returned instanceof \Generator) {
            throw new \InvalidArgumentException("build returned a Generator, so nothing was saved: its body was not run, because {$entry} calls build as a plain function. Write the ops in a build without yield");
        }
        if (is_object($returned) && method_exists($returned, 'then')) {
            throw new \InvalidArgumentException("build returned an object with a then method, so nothing was saved: {$entry} saves when build returns. Wait inside build for the work the object stands for");
        }
    }
}
