<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\RowsOp;

/** RowsOp: what the lines of one call of a row method have in common. */
final class RowsOpTest extends TestCase
{
    public function testTheHeadEndsWhereTheRowsBegin(): void
    {
        self::assertSame('{"op":"rows","sheet":"S"', RowsOp::head('rows', 'S', null));
        self::assertSame('{"op":"appendRows","sheet":"S","columns":[{"type":"date"},{}]', RowsOp::head('appendRows', 'S', [['type' => 'date'], []]));
    }
}
