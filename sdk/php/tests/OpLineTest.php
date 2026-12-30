<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\OpLine;
use XlsxGraft\Tests\Support\Refusal;

/** OpLine: the line of an op from its keys. */
final class OpLineTest extends TestCase
{
    use Refusal;

    public function testTheKeysAreWrittenInTheirOrderAndOnlyANullOfTheGivenOnesIsLeftOut(): void
    {
        $required = ['z' => 'a/é', 'width' => null];
        $given = ['off' => false, 'none' => null, 'zero' => 0, 'half' => 0.5, 'empty' => '', 'group' => ['inner_key' => []]];

        self::assertSame('{"op":"x","z":"a/é","width":null,"off":false,"zero":0,"half":0.5,"empty":"","group":{"innerKey":{}}}', OpLine::text('x', $required, $given));
        self::assertSame('{"op":"x"}', OpLine::text('x', []));
        self::assertSame('{"op":"x","z":1', OpLine::head('x', ['z' => 1]));
    }

    public function testAValueThatJsonCannotWriteIsRefusedAtItsKey(): void
    {
        self::assertRefused('the value at "/a" is NAN, which JSON has no number for', static fn() => OpLine::text('x', ['a' => NAN]));
        self::assertRefused('the value at "/b" is of the type stdClass, which this package does not write as JSON', static fn() => OpLine::text('x', ['a' => 1], ['b' => new \stdClass()]));
        self::assertRefused('the value at "/b/c" is a string that is not UTF-8', static fn() => OpLine::text('x', [], ['b' => ['c' => "\xff"]]));
    }

    public function testAnArrayMayBeNested512Deep(): void
    {
        $array = [];
        for ($i = 1; $i < 512; $i++) {
            $array = ['a' => $array];
        }

        self::assertSame('{"op":"x","b":'.str_repeat('{"a":', 511).'{}'.str_repeat('}', 511).'}', OpLine::text('x', ['b' => $array]));
        self::assertRefused('the value at "/b/a" nests arrays and objects more than 512 deep', static fn() => OpLine::text('x', ['b' => ['a' => $array]]));
    }
}
