<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\CellError;
use XlsxGraft\Row;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\TimeOfDay;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;
use XlsxGraft\XlsxReader;

/**
 * What `Cell` returns as a caller writes it, with the public names alone and
 * the engine's real CLI: saved in a workbook and read back. The reader gives
 * the values alone, so this does not see what the style `Head` sets, the text
 * and the range of a formula, or that `Cell::value(null)` writes an empty cell
 * where null writes none; {@see CellTest} has the arrays that ask for them.
 */
final class CellUsageTest extends TestCase
{
    use SameValue;

    protected function setUp(): void
    {
        Engine::cli();
    }

    public function testEveryFunctionOfCellIsWrittenWithRawOpAndReadBack(): void
    {
        $written = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
            $book->rawOp(['op' => 'style', 'name' => 'Head', 'font' => ['bold' => true]]);
            // Without a date format, a date or a time is read as a number.
            foreach (['Day' => 'yyyy-mm-dd', 'Clock' => 'hh:mm:ss.000', 'At' => 'yyyy-mm-dd hh:mm:ss.000', 'Long' => '[h]:mm:ss.000'] as $name => $format) {
                $book->rawOp(['op' => 'style', 'name' => $name, 'numberFormat' => $format]);
            }
            $book->rawOp(['op' => 'rows', 'sheet' => 'S', 'columns' => [['type' => 'date', 'style' => 'Day']], 'rows' => [
                ['cells' => [Cell::value('2024-01-31'), Cell::string('007'), Cell::number(3), Cell::number(1.5, 'Head'), Cell::bool(false), Cell::date('2024-02-29', 'Day')]],
                ['cells' => [Cell::value(null), Cell::time('08:30:00.500', 'Clock'), Cell::datetime('2024-01-31T08:30:00.123', 'At'), Cell::error('#N/A')]],
                ['cells' => [null, Cell::duration('36:15', 'Long'), Cell::durationSeconds(130500, 'Long'), Cell::durationSeconds(1.001, 'Long')]],
                ['cells' => [null, Cell::formula('SUM(C1:D1)', 4.5), Cell::formula('C1>5', false, 'C4', 'Head'), Cell::string('', 'Head')]],
            ]]);
        });
        self::assertSame([], $written->diagnostics);

        $rows = [];
        $read = XlsxReader::openBytes($written->value->workbook ?? '', static function (Book $book) use (&$rows): void {
            foreach ($book->sheet()->rows() as $row) {
                $rows[] = $row;
            }
        });

        self::assertTrue($read->success);
        self::assertSameValue([
            new Row(1, [new CalendarDate(2024, 1, 31), '007', 3.0, 1.5, false, new CalendarDate(2024, 2, 29)]),
            new Row(2, [null, new TimeOfDay(8, 30, 0, 500), new \DateTimeImmutable('2024-01-31 08:30:00.123', new \DateTimeZone('UTC')), new CellError('#N/A')]),
            new Row(3, [null, 130500.0, 130500.0, 1.001]),
            new Row(4, [null, 4.5, false, '']),
        ], $rows);
    }
}
