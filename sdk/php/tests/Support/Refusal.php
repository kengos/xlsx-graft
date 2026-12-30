<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/** The whole message of a refused argument, for a test case. */
trait Refusal
{
    /** That `$call` throws an \InvalidArgumentException itself, no class derived from it, whose message is `$message`. */
    private static function assertRefused(string $message, callable $call): void
    {
        $thrown = null;
        try {
            $call();
        } catch (\InvalidArgumentException $e) {
            $thrown = [$e::class, $e->getMessage()];
        }

        self::assertSame([\InvalidArgumentException::class, $message], $thrown);
    }
}
