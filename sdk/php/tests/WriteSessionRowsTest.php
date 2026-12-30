<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\CalendarDate;
use XlsxGraft\Cell;
use XlsxGraft\ClosedException;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\WriteSession;

/** What the row methods send and read when the rows of a call fit in one op, seen by a CLI that records the lines. */
final class WriteSessionRowsTest extends TestCase
{
    use Refusal;

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function calls(): iterable
    {
        yield 'rows' => [static fn(WriteSession $book) => $book->rows('S', [['a', null, 3]]), '{"op":"rows","sheet":"S","rows":[{"cells":["a",null,3]}]}'];
        yield 'appendRows' => [static fn(WriteSession $book) => $book->appendRows('S', [['a'], ['b']]), '{"op":"appendRows","sheet":"S","rows":[{"cells":["a"]},{"cells":["b"]}]}'];
        yield 'replaceRows' => [static fn(WriteSession $book) => $book->replaceRows('S', [['a']]), '{"op":"replaceRows","sheet":"S","rows":[{"cells":["a"]}]}'];
        yield 'columns' => [
            static fn(WriteSession $book) => $book->rows('S', [[1]], columns: [['type' => 'date', 'style' => 'Day'], []]),
            '{"op":"rows","sheet":"S","columns":[{"type":"date","style":"Day"},{}],"rows":[{"cells":[1]}]}',
        ];
        yield 'columns of appendRows' => [static fn(WriteSession $book) => $book->appendRows('S', [], columns: [[]]), '{"op":"appendRows","sheet":"S","columns":[{}],"rows":[]}'];
        yield 'columns of replaceRows' => [static fn(WriteSession $book) => $book->replaceRows('S', [], columns: [[]]), '{"op":"replaceRows","sheet":"S","columns":[{}],"rows":[]}'];
        yield 'no columns, which are sent' => [static fn(WriteSession $book) => $book->rows('S', [], columns: []), '{"op":"rows","sheet":"S","columns":[],"rows":[]}'];
        yield 'a column with a snake_case key, which is sent in camelCase, and a column that is a list array, which is sent as it is' => [static fn(WriteSession $book) => $book->rows('S', [], columns: [['no_such' => []], ['date']]), '{"op":"rows","sheet":"S","columns":[{"noSuch":{}},["date"]],"rows":[]}'];
        yield 'no rows' => [static fn(WriteSession $book) => $book->rows('S', []), '{"op":"rows","sheet":"S","rows":[]}'];
        yield 'a row that gives its number and its height' => [static fn(WriteSession $book) => $book->rows('S', [['row' => 5, 'height' => 30, 'cells' => [Cell::string('007')]]]), '{"op":"rows","sheet":"S","rows":[{"row":5,"height":30,"cells":[{"string":"007"}]}]}'];
        yield 'values that a cell converts' => [static fn(WriteSession $book) => $book->rows('S', [[new CalendarDate(2024, 1, 31)], []]), '{"op":"rows","sheet":"S","rows":[{"cells":[{"date":"2024-01-31"}]},{"cells":[]}]}'];
        yield 'rows with keys, which are not used' => [static fn(WriteSession $book) => $book->rows('S', ['a' => [1], 7 => [2]]), '{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}'];
        yield 'a generator whose keys come twice' => [static fn(WriteSession $book) => $book->rows('S', self::twice()), '{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]},{"cells":[1]},{"cells":[2]}]}'];
        yield 'an iterator' => [static fn(WriteSession $book) => $book->rows('S', new \ArrayIterator([[1]])), '{"op":"rows","sheet":"S","rows":[{"cells":[1]}]}'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('calls')]
    public function testARowMethodSendsRowsThatFitInOneOpAsOneOp(callable $write, string $line): void
    {
        self::assertSame(['{"op":"create"}', $line, '{"op":"save"}'], WriteCli::sent($write));
    }

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function refused(): iterable
    {
        $list = 'the value at "/columns" is an array whose keys are not 0, 1, 2 and so on in order, but the columns are a list array with one array for each column, such as [[\'type\' => \'date\'], []]';
        $column = 'but a column is an array such as [\'type\' => \'date\'], [] for a column that declares nothing';
        $row = 'which is no row: a row is a list array of cells, or an array with "cells"';

        yield 'one column in place of the columns' => [static fn(WriteSession $book) => $book->rows('S', self::unread(), columns: ['type' => 'date']), $list];
        yield 'columns with a gap' => [static fn(WriteSession $book) => $book->appendRows('S', self::unread(), columns: [1 => ['type' => 'date']]), $list];
        yield 'a column that is a string' => [static fn(WriteSession $book) => $book->replaceRows('S', self::unread(), columns: [[], 'date']), "the value at \"/columns/1\" is of the type string, {$column}"];
        yield 'a column that is null' => [static fn(WriteSession $book) => $book->rows('S', self::unread(), columns: [null]), "the value at \"/columns/0\" is of the type null, {$column}"];
        yield 'an object in a column' => [static fn(WriteSession $book) => $book->rows('S', self::unread(), columns: [['type' => new \stdClass()]]), 'the value at "/columns/0/type" is of the type stdClass, which this package does not write as JSON'];
        yield 'a sheet that is not UTF-8' => [static fn(WriteSession $book) => $book->rows("\xff", self::unread()), 'the value at "/sheet" is a string that is not UTF-8'];
        yield 'a row that is a string, by its place and not its key' => [static fn(WriteSession $book) => $book->rows('S', ['a' => [1], 'b' => 'x']), "the value at \"/rows/1\" is of the type string, {$row}"];
        yield 'a cell of the third row a generator gives, whose key is 0 again' => [static fn(WriteSession $book) => $book->rows('S', self::twice(NAN)), 'the value at "/rows/2/cells/0" is NAN, which JSON has no number for'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('refused')]
    public function testARowMethodThatRefusesAnArgumentSendsNoRowOfTheOpNotComplete(callable $write, string $message): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book) use ($write, $message): void {
            $book->addSheet('Before');
            self::assertRefused($message, static fn() => $write($book));
            $book->addSheet('After');
        });

        self::assertSame(['{"op":"create"}', '{"op":"addSheet","name":"Before"}', '{"op":"addSheet","name":"After"}', '{"op":"save"}'], $lines);
    }

    public function testAnExceptionOfTheRowsLeavesTheMethodAsItIsAndNoRowOfTheOpNotCompleteIsSent(): void
    {
        $mine = new \RuntimeException('mine');
        $rows = (static function () use ($mine): \Generator {
            yield [1];
            throw $mine;
        })();
        $caught = null;
        $lines = WriteCli::sent(static function (WriteSession $book) use ($rows, &$caught): void {
            try {
                $book->rows('S', $rows);
            } catch (\RuntimeException $e) {
                $caught = $e;
            }
            $book->addSheet('After');
        });

        self::assertSame($mine, $caught);
        self::assertSame(['{"op":"create"}', '{"op":"addSheet","name":"After"}', '{"op":"save"}'], $lines);
    }

    public function testAGeneratorThatWasReadBeforeThrowsWhatPhpThrows(): void
    {
        $read = self::twice();
        foreach ($read as $row) {
            self::assertIsArray($row);
        }
        $begun = self::twice();
        $begun->next();
        $thrown = [];
        $lines = WriteCli::sent(static function (WriteSession $book) use ($read, $begun, &$thrown): void {
            foreach ([$read, $begun] as $rows) {
                try {
                    $book->rows('S', $rows);
                } catch (\Exception $e) {
                    $thrown[] = [$e::class, $e->getMessage()];
                }
            }
        });

        self::assertSame([
            [\Exception::class, 'Cannot traverse an already closed generator'],
            [\Exception::class, 'Cannot rewind a generator that was already run'],
        ], $thrown);
        self::assertSame(['{"op":"create"}', '{"op":"save"}'], $lines);
    }

    public function testAnOpThatTheRowsWriteIsSentBeforeTheOpOfTheRows(): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book): void {
            $rows = (static function () use ($book): \Generator {
                yield [1];
                $book->style('Late');
                yield [Cell::number(2, 'Late')];
            })();
            $book->rows('S', $rows);
        });

        self::assertSame(['{"op":"create"}', '{"op":"style","name":"Late"}', '{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[{"number":2,"style":"Late"}]}]}', '{"op":"save"}'], $lines);
    }

    public function testTheRowsMayAskWhetherTheSessionHasStopped(): void
    {
        $stopped = null;
        $lines = WriteCli::sent(static function (WriteSession $book) use (&$stopped): void {
            $rows = (static function () use ($book, &$stopped): \Generator {
                yield [1];
                $book->style('Late');
                $stopped = $book->stopped();
                yield [2];
            })();
            $book->rows('S', $rows);
        });

        self::assertFalse($stopped);
        self::assertSame(['{"op":"create"}', '{"op":"style","name":"Late"}', '{"op":"rows","sheet":"S","rows":[{"cells":[1]},{"cells":[2]}]}', '{"op":"save"}'], $lines);
    }

    public function testARowMethodUsedAfterBuildEndedThrowsBeforeItLooksAtItsArguments(): void
    {
        $kept = null;
        WriteCli::sent(static function (WriteSession $book) use (&$kept): void {
            $kept = $book;
        });
        self::assertInstanceOf(WriteSession::class, $kept);

        $thrown = null;
        try {
            $kept->rows('S', self::unread(), columns: ['date']);
        } catch (ClosedException $e) {
            $thrown = [$e->getMessage(), $e->getPrevious()];
        }
        self::assertSame(['the write session has ended: use it only inside build', null], $thrown);
    }

    /**
     * Rows whose keys are 0 and 1, twice.
     *
     * @return \Generator<int, list<int|float>>
     */
    private static function twice(int|float $third = 1): \Generator
    {
        yield from [[1], [2]];
        yield from [[$third], [2]];
    }

    /** @return \Generator<int, list<int>> rows that fail the test when they are read */
    private static function unread(): \Generator
    {
        self::fail('the rows were read');
        yield [1]; // @phpstan-ignore deadCode.unreachable
    }
}
