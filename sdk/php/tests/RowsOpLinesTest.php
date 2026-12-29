<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\RowsLine;
use XlsxGraft\RowsOpLines;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\SameValue;

/** RowsOpLines: where the rows of a call are split, and which element each line starts at. */
final class RowsOpLinesTest extends TestCase
{
    use Refusal;
    use SameValue;

    /** @return iterable<string, array{int, list<mixed>, list<array{string, int}>}> the limit, the rows, and the rows and the first element of each line */
    public static function splits(): iterable
    {
        // `{"h":1,"rows":[]}` is 17 bytes, a row of one digit 13.
        yield 'a line as long as the limit' => [44, [[1], [2], [3]], [['{"cells":[1]},{"cells":[2]}', 0], ['{"cells":[3]}', 2]]];
        yield 'a line one byte longer than the limit' => [43, [[1], [2], [3]], [['{"cells":[1]}', 0], ['{"cells":[2]}', 1], ['{"cells":[3]}', 2]]];
        yield 'a third row that fits exactly' => [58, [[1], [2], [3]], [['{"cells":[1]},{"cells":[2]},{"cells":[3]}', 0]]];
        yield 'a first row longer than the limit' => [44, [[1111111111111111], [2], [3], [4]], [['{"cells":[1111111111111111]}', 0], ['{"cells":[2]},{"cells":[3]}', 1], ['{"cells":[4]}', 3]]];
        yield 'a head longer than the limit' => [5, [[1], [2]], [['{"cells":[1]}', 0], ['{"cells":[2]}', 1]]];
        yield 'characters of three bytes each' => [47, [['ああ'], [2], [3]], [['{"cells":["ああ"]}', 0], ['{"cells":[2]},{"cells":[3]}', 1]]];
        yield 'one row' => [44, [[1]], [['{"cells":[1]}', 0]]];
        yield 'no row' => [44, [], [['', 0]]];
    }

    /**
     * @param list<mixed> $rows
     * @param list<array{string, int}> $expected
     */
    #[DataProvider('splits')]
    public function testARowThatWouldMakeALineTooLongStartsTheNextOne(int $limit, array $rows, array $expected): void
    {
        $lines = new RowsOpLines('{"h":1', $limit);
        $made = [];
        foreach ($rows as $row) {
            $made[] = $lines->add($row);
        }
        $made[] = $lines->end();

        self::assertSameValue(array_map(static fn(array $line): RowsLine => new RowsLine("{\"h\":1,\"rows\":[{$line[0]}]}", $line[1]), $expected), array_values(array_filter($made)));
    }

    public function testALineIsReturnedWhenTheRowAfterItIsTaken(): void
    {
        $lines = new RowsOpLines('{"h":1', 44);

        self::assertNull($lines->add([1]));
        self::assertNull($lines->add([2]));
        self::assertSameValue(new RowsLine('{"h":1,"rows":[{"cells":[1]},{"cells":[2]}]}', 0), $lines->add([3]));
        self::assertNull($lines->add([4]));
    }

    public function testARefusedRowIsNamedByItsPlaceInAllTheRowsAndIsNotTaken(): void
    {
        $lines = new RowsOpLines('{"h":1', 44);
        array_map($lines->add(...), [[1], [2], [3]]);

        self::assertRefused('the value at "/rows/3/cells/0" is NAN, which JSON has no number for', static fn() => $lines->add([NAN]));
        self::assertSameValue(new RowsLine('{"h":1,"rows":[{"cells":[3]}]}', 2), $lines->end());
    }
}
