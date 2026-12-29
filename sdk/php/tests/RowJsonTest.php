<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\CellError;
use XlsxGraft\Row;
use XlsxGraft\RowJson;
use XlsxGraft\TimeOfDay;

/** RowJson: the JSON of one row of a row method, and the values that are no row. */
final class RowJsonTest extends TestCase
{
    /** @return iterable<string, array{mixed, string}> */
    public static function rows(): iterable
    {
        yield 'a list array of cells' => [['a', null, 3.0, new CalendarDate(2024, 1, 31), Cell::string('007')], '{"cells":["a",null,3.0,{"date":"2024-01-31"},{"string":"007"}]}'];
        yield 'an empty array, a row with no cell' => [[], '{"cells":[]}'];
        yield 'an array with cells, its keys in their order' => [['row' => 5, 'cells' => [1, [ 'string' => 'a']], 'height' => 30.0], '{"row":5,"cells":[1,{"string":"a"}],"height":30.0}'];
        yield 'an array with cells that hold the values a cell converts' => [['row' => 2, 'cells' => [new CalendarDate(2024, 1, 31), new \DateTimeImmutable('2024-01-31T08:30:00.123Z'), new CellError('#N/A'), new TimeOfDay(8, 30, 0, 500)]], '{"row":2,"cells":[{"date":"2024-01-31"},{"datetime":"2024-01-31T08:30:00.123"},{"error":"#N/A"},{"time":"08:30:00.500"}]}'];
        yield 'cells that are empty' => [['cells' => []], '{"cells":[]}'];
        yield 'cells, row and height that are null, sent as they are' => [['cells' => null, 'row' => null, 'height' => null], '{"cells":null,"row":null,"height":null}'];
        yield 'keys the package does not know, in camelCase' => [['some_key' => ['inner_key' => []], 'cells' => [1]], '{"someKey":{"innerKey":{}},"cells":[1]}'];
        yield 'an int key beside cells' => [['cells' => ['a'], 0 => 'x'], '{"cells":["a"],"0":"x"}'];
    }

    #[DataProvider('rows')]
    public function testARowIsWrittenAsJson(mixed $row, string $json): void
    {
        self::assertSame($json, RowJson::text($row, 7));
    }

    public function testAFloatIsWrittenWithAllItsDigitsWhateverTheSettings(): void
    {
        $precision = (string) ini_set('serialize_precision', '5');
        try {
            $written = [RowJson::text([0.1 + 0.2], 0), RowJson::text(['cells' => [0.1 + 0.2], 'height' => 0.1 + 0.2], 1)];
        } finally {
            ini_set('serialize_precision', $precision);
        }

        self::assertSame(['{"cells":[0.30000000000000004]}', '{"cells":[0.30000000000000004],"height":0.30000000000000004}'], $written);
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function refusedRows(): iterable
    {
        $at = 'the value at "/rows/7"';
        $cells = 'the value at "/rows/7/cells"';
        $names = $at.' is an array with string keys and no "cells", which is no row: give array_values($row), or fetch with PDO::FETCH_NUM, for the cells in order; a row that gives its number or its height is [\'row\' => 5, \'cells\' => [...]]';
        $gap = $at.' is an array whose keys are not 0, 1, 2 and so on in order, which is no row: put null where a cell is empty, and sort the keys with ksort($row) when they were set out of order; array_values() would move the cells to other columns';
        $list = 'but the cells of a row are a list array, [] for a row with no cell';
        $row = 'which is no row: a row is a list array of cells, or an array with "cells"';

        yield 'string keys' => [['id' => 1, 'name' => 'a'], $names];
        yield 'one string key' => [['Cells' => [1]], $names];
        yield 'int and string keys, as PDO::FETCH_BOTH gives' => [['id' => 1, 0 => 1, 'name' => 'a', 1 => 'a'], $at.' is an array with both integer and string keys, which is no row: give the cells alone as a list (PDO::FETCH_NUM, not PDO::FETCH_BOTH)'];
        yield 'a gap in the keys' => [[0 => 'a', 2 => 'c'], $gap];
        yield 'keys from 1' => [[1 => 'a'], $gap];
        yield 'keys out of order' => [[1 => 'b', 0 => 'a'], $gap];
        yield 'a Row' => [new Row(1, ['a']), $at.' is a XlsxGraft\Row, a row that was read, which is not written as it is: give $row->values'];
        yield 'a stdClass' => [(object) ['cells' => [1]], $at.' is of the type stdClass, which is no row: decode the JSON with json_decode($json, true)'];
        yield 'a class that extends stdClass, which json_decode() does not give' => [new class extends \stdClass {}, "{$at} is of the type stdClass@anonymous, {$row}"];
        yield 'a string' => ['a', "{$at} is of the type string, {$row}"];
        yield 'an int' => [1, "{$at} is of the type int, {$row}"];
        yield 'null' => [null, "{$at} is of the type null, {$row}"];
        yield 'a generator' => [(static fn(): \Generator => yield 1)(), "{$at} is of the type Generator, {$row}"];
        yield 'an ArrayObject' => [new \ArrayObject([1]), "{$at} is of the type ArrayObject, {$row}"];
        yield 'cells with a gap' => [['cells' => [0 => 'a', 2 => 'c']], "{$cells} is an array whose keys are not 0, 1, 2 and so on in order, {$list}"];
        yield 'cells with string keys' => [['cells' => ['a' => 1]], "{$cells} is an array whose keys are not 0, 1, 2 and so on in order, {$list}"];
        yield 'a column named cells, as PDO::FETCH_BOTH gives' => [['cells' => 5, 0 => 5], "{$cells} is of the type int, {$list}"];
        yield 'cells that are an ArrayObject' => [['cells' => new \ArrayObject()], "{$cells} is of the type ArrayObject, {$list}"];
        yield 'a cell of a list array' => [['a', NAN], 'the value at "/rows/7/cells/1" is NAN, which JSON has no number for'];
        yield 'a cell of cells' => [['row' => 1, 'cells' => [1, 2, [3]]], 'the value at "/rows/7/cells/2" is a list array, which is no cell: a cell is one value, or a tagged cell such as [\'string\' => \'007\']'];
        yield 'a height JSON has no number for' => [['cells' => [], 'height' => INF], 'the value at "/rows/7/height" is INF, which JSON has no number for'];
        yield 'a date beside cells' => [['cells' => [], 'row' => new CalendarDate(2024, 1, 31)], 'the value at "/rows/7/row" is of the type XlsxGraft\CalendarDate, which this package does not write as JSON'];
        yield 'two keys that are the same in camelCase' => [['cells' => [], 'some_key' => 1, 'someKey' => 2], $at.' has two keys that are both someKey in camelCase'];
    }

    #[DataProvider('refusedRows')]
    public function testAValueThatIsNoRowIsRefusedWithItsPlace(mixed $row, string $message): void
    {
        self::assertRefused($message, $row, 7);
    }

    public function testTheMessageNamesTheRowByTheIndexGiven(): void
    {
        self::assertRefused('the value at "/rows/0/cells/0" is NAN, which JSON has no number for', [NAN], 0);
        self::assertRefused('the value at "/rows/12/cells" is of the type int, but the cells of a row are a list array, [] for a row with no cell', ['cells' => 1], 12);
        self::assertRefused('the value at "/rows/4999/height" is INF, which JSON has no number for', ['cells' => [], 'height' => INF], 4999);
    }

    private static function assertRefused(string $message, mixed $row, int $index): void
    {
        try {
            RowJson::text($row, $index);
            self::fail('no InvalidArgumentException');
        } catch (\InvalidArgumentException $e) {
            self::assertSame([\InvalidArgumentException::class, $message], [$e::class, $e->getMessage()]);
        }
    }
}
