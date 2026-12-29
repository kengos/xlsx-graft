<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\CellError;
use XlsxGraft\CellJson;
use XlsxGraft\Row;
use XlsxGraft\RowJson;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\TimeOfDay;
use XlsxGraft\XlsxReader;

/**
 * That the engine reads what RowJson and CellJson write. It calls the
 * package's own classes, as no method of the session takes a row or a cell
 * value yet, and gives their text as it is to the engine's real CLI.
 */
final class RowJsonEngineTest extends TestCase
{
    use SameValue;

    private string $dir;

    protected function setUp(): void
    {
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testTheEngineReadsEveryValueARowTakes(): void
    {
        $utc = new \DateTimeZone('UTC');
        $rows = [
            [new CalendarDate(2024, 1, 31), new TimeOfDay(8, 30, 0, 500), new \DateTimeImmutable('2024-01-31T08:30:00.123999+09:00'), Cell::durationSeconds(1.001), 'a', 3, 1.5, true],
            [null, null, new \DateTime('9999-12-31T23:59:59.999Z'), null, new CellError('#N/A')],
            [],
            ['row' => 6, 'height' => 30, 'cells' => [null, null, null, null, Cell::string('007'), Cell::formula('F1*2', 6)]],
        ];
        // Without a date format, a date or a time is read as a number.
        $styles = $columns = [];
        foreach (['Day' => 'yyyy-mm-dd', 'Clock' => 'hh:mm:ss.000', 'At' => 'yyyy-mm-dd hh:mm:ss.000', 'Long' => '[h]:mm:ss.000'] as $name => $format) {
            $styles[] = "{\"op\":\"style\",\"name\":\"{$name}\",\"numberFormat\":\"{$format}\"}";
            $columns[] = "{\"style\":\"{$name}\"}";
        }
        $written = [];
        foreach ($rows as $i => $row) {
            $written[] = RowJson::text($row, $i);
        }

        self::assertSameValue([
            new Row(1, [new CalendarDate(2024, 1, 31), new TimeOfDay(8, 30, 0, 500), new \DateTimeImmutable('2024-01-31 08:30:00.123', $utc), 1.001, 'a', 3.0, 1.5, true]),
            new Row(2, [null, null, new \DateTimeImmutable('9999-12-31 23:59:59.999', $utc), null, new CellError('#N/A')]),
            new Row(6, [null, null, null, null, '007', 6.0]),
        ], $this->saved(...[...$styles, '{"op":"rows","sheet":"S","columns":['.implode(',', $columns).'],"rows":['.implode(',', $written).']}']));
    }

    public function testARowWithNoCellTakesItsNumberAndARowWithCellsTakesWhatACellConverts(): void
    {
        $written = [];
        foreach ([['a'], [], ['b'], ['row' => 6, 'cells' => [new CalendarDate(2024, 1, 31)]]] as $i => $row) {
            $written[] = RowJson::text($row, $i);
        }

        self::assertSameValue(
            [new Row(1, ['a']), new Row(3, ['b']), new Row(6, [new CalendarDate(2024, 1, 31)])],
            $this->saved('{"op":"style","name":"Day","numberFormat":"yyyy-mm-dd"}', '{"op":"rows","sheet":"S","columns":[{"style":"Day"}],"rows":['.implode(',', $written).']}'),
        );
    }

    public function testTheEngineReadsTheMembersOfACellOp(): void
    {
        $values = ['A1' => 'a', 'B1' => new CalendarDate(2024, 1, 31), 'C1' => Cell::string('007'), 'D1' => ['number' => 2]];
        $ops = ['{"op":"style","name":"Day","numberFormat":"yyyy-mm-dd"}'];
        foreach ($values as $at => $value) {
            $ops[] = "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"{$at}\",".implode(',', CellJson::members($value, $at === 'B1' ? 'Day' : null)).'}';
        }

        self::assertSameValue([new Row(1, ['a', new CalendarDate(2024, 1, 31), '007', 2.0])], $this->saved(...$ops));
    }

    /**
     * The rows read from the sheet `S` of a workbook the CLI makes with `$ops`.
     *
     * @return list<Row>
     */
    private function saved(string ...$ops): array
    {
        $lines = ['{"op":"create"}', '{"op":"addSheet","name":"S"}', ...$ops, '{"op":"save"}'];
        file_put_contents("{$this->dir}/ops", implode("\n", $lines)."\n");
        $command = implode(' ', array_map(escapeshellarg(...), [Engine::cli(), 'write', '--format=json', "--output={$this->dir}/out.xlsx"]));
        exec("{$command} < ".escapeshellarg("{$this->dir}/ops").' 2>&1', $printed, $status);
        self::assertSame(0, $status, implode("\n", $printed));

        $rows = [];
        $read = XlsxReader::open("{$this->dir}/out.xlsx", static function (Book $book) use (&$rows): void {
            foreach ($book->sheet('S')->rows() as $row) {
                $rows[] = $row;
            }
        });
        self::assertTrue($read->success);

        return $rows;
    }
}
