<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\CellOp;
use XlsxGraft\Tests\Support\Refusal;

/** CellOp: the line of a `cell` op. */
final class CellOpTest extends TestCase
{
    use Refusal;

    public function testTheMembersOfTheCellComeBetweenItsPlaceAndReplaceFormat(): void
    {
        self::assertSame('{"op":"cell","sheet":"S","at":"A1","value":"a","style":"Head","replaceFormat":true}', CellOp::cell('S', 'A1', 'a', 'Head', true));
        self::assertSame('{"op":"cell","sheet":"S","at":"A1","replaceFormat":true,"value":null}', CellOp::cell('S', 'A1', ['replaceFormat' => true, 'value' => null], null, null));
        self::assertSame('{"op":"cell","sheet":"S","at":"A1","value":null,"replaceFormat":false}', CellOp::cell('S', 'A1', ['replaceFormat' => true, 'value' => null], null, false));
    }

    public function testAStyleAloneHasNoValue(): void
    {
        self::assertSame('{"op":"cell","sheet":"S","at":"A1","style":"Head"}', CellOp::style('S', 'A1', 'Head', null));
        self::assertSame('{"op":"cell","sheet":"S","at":"A1","style":"Head","replaceFormat":false}', CellOp::style('S', 'A1', 'Head', false));
    }

    public function testAKeyTheMethodSetsIsRefusedInEitherOrder(): void
    {
        $message = 'the value at "/value" has the key op, which the method sets from its own argument: leave it out of the cell';

        self::assertRefused($message, static fn() => CellOp::cell('S', 'A1', ['at' => 'A1', 'op' => 'cell'], null, null));
        self::assertRefused($message, static fn() => CellOp::cell('S', 'A1', ['op' => null, 'sheet' => 'S'], null, null));
    }
}
