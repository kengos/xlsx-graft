<?php

declare(strict_types=1);

namespace XlsxGraft\Tests\Support;

/** The strict comparison of two values, for a test case. */
trait SameValue
{
    /** The values and their types: a float 2.0 is not the int 2, which `assertEquals` would not tell. */
    private static function assertSameValue(mixed $expected, mixed $actual): void
    {
        self::assertSame(var_export($expected, true), var_export($actual, true));
    }
}
