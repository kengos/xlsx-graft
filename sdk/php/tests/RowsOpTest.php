<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\RowsOp;
use XlsxGraft\Tests\Support\Refusal;

/** RowsOp: the two parts of the line of a row method. */
final class RowsOpTest extends TestCase
{
    use Refusal;

    public function testTheHeadEndsWhereTheRowsBegin(): void
    {
        self::assertSame('{"op":"rows","sheet":"S"', RowsOp::head('rows', 'S', null));
        self::assertSame('{"op":"appendRows","sheet":"S","columns":[{"type":"date"},{}]', RowsOp::head('appendRows', 'S', [['type' => 'date'], []]));
    }

    public function testTheLineClosesTheHeadAfterTheRows(): void
    {
        self::assertSame('{"op":"rows","rows":[]}', RowsOp::line('{"op":"rows"', []));
        self::assertSame('{"op":"rows","rows":[{"cells":[1]},{"cells":[]}]}', RowsOp::line('{"op":"rows"', new \ArrayIterator([5 => [1], 3 => []])));
        self::assertRefused('the value at "/rows/1/cells/0" is NAN, which JSON has no number for', static fn() => RowsOp::line('{"op":"rows"', [5 => [1], 3 => [NAN]]));
    }
}
