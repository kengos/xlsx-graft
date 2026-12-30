<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\OpsLineLimit;

/** The longest line the package sends, from the JSON of the policy. */
final class OpsLineLimitTest extends TestCase
{
    /** @return iterable<string, array{string|null, int}> */
    public static function policies(): iterable
    {
        yield 'no policy' => [null, 65536];
        yield 'a policy without the limit' => ['{"maxEntries":1}', 65536];
        yield 'a limit below 64 KiB' => ['{"maxOpsLineBytes":65535}', 65535];
        yield 'a limit above 64 KiB' => ['{"maxOpsLineBytes":65537}', 65536];
        yield 'a limit of 1' => ['{"maxOpsLineBytes":1}', 1];
        yield 'a limit of 0, which the engine refuses' => ['{"maxOpsLineBytes":0}', 65536];
        yield 'a negative limit, which the engine refuses' => ['{"maxOpsLineBytes":-1}', 65536];
        yield 'a float, which the engine refuses' => ['{"maxOpsLineBytes":10.0}', 65536];
        yield 'a string, which the engine refuses' => ['{"maxOpsLineBytes":"10"}', 65536];
        yield 'a policy that is a list, which the engine refuses' => ['[1]', 65536];
    }

    #[DataProvider('policies')]
    public function testTheLimitIsThePolicysWhenItIsBelow64KiB(?string $policy, int $limit): void
    {
        self::assertSame($limit, OpsLineLimit::of($policy));
    }
}
