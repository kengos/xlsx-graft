<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Book;
use XlsxGraft\ClosedException;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Row;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Rows;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\Tests\Support\ThrowingFilter;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;
use XlsxGraft\XlsxReader;

/**
 * The row methods with rows that take more than one op and the engine's real
 * CLI: the rows read back from the workbook saved, the element of the rows the
 * engine stopped at, and what is read of the rows once it has.
 */
final class WriteSessionRowsSavedTest extends TestCase
{
    use SameValue;

    private string $dir;

    private string $path;

    protected function setUp(): void
    {
        Engine::cli();
        $this->dir = Engine::tempDir();
        $this->path = "{$this->dir}/out.xlsx";
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function test100000RowsAreSavedOnceEachInTheirOrder(): void
    {
        $result = (new Writer())->create($this->path, static function (WriteSession $book): void {
            $book->addSheet('Sheet1');
            $book->rows('Sheet1', Rows::numbers(100000), columns: [['type' => 'number']]);
        });

        self::assertSameValue(self::saved(new WriteOutputSheet('Sheet1', true, 1, 100000, null)), $result);
        $count = 0;
        $others = [];
        $read = XlsxReader::open($this->path, static function (Book $book) use (&$count, &$others): void {
            foreach ($book->sheet('Sheet1')->rows() as $row) {
                if ([$row->number, $row->values] !== [$count + 1, [(float) $count]]) {
                    $others[] = $row;
                }
                $count++;
            }
        });
        self::assertTrue($read->success);
        self::assertSame([100000, []], [$count, $others]);
    }

    public function testTheRowNumbersGoOnFromOneOpLineToTheNext(): void
    {
        $result = self::limited(75)->create($this->path, static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', [[1], [2], [3], ['row' => 10, 'cells' => [4]], [5], [6]]);
        });

        self::assertSameValue(self::saved(new WriteOutputSheet('S', true, 1, 12, null)), $result);
        self::assertSameValue([new Row(1, [1.0]), new Row(2, [2.0]), new Row(3, [3.0]), new Row(10, [4.0]), new Row(11, [5.0]), new Row(12, [6.0])], $this->read('S'));
    }

    public function testAppendRowsAndReplaceRowsWriteTheRowsOfAllTheirOpLines(): void
    {
        $five = static fn(): \Generator => Rows::numbers(5, 1);
        copy(Engine::fixture('merged.xlsx'), $this->path);
        $before = $this->read('Sheet1');
        $result = self::limited(100)->open(Engine::fixture('merged.xlsx'), $this->path, static fn(WriteSession $book) => $book->appendRows('Sheet1', $five()));
        self::assertSameValue(self::saved(new WriteOutputSheet('Sheet1', false, 9, 13, 'appendRows'), 4), $result);
        self::assertSameValue([...$before, ...self::numbered(range(1, 5), 9)], $this->read('Sheet1'));

        $result = self::limited(100)->open(Engine::fixture('merged.xlsx'), $this->path, static fn(WriteSession $book) => $book->replaceRows('Sheet1', $five()));
        self::assertSameValue(self::saved(new WriteOutputSheet('Sheet1', false, 1, 5, 'replaceRows'), 4), $result);
        self::assertSameValue(self::numbered(range(1, 5)), $this->read('Sheet1'));
    }

    public function testReplaceRowsWithNoRowsRemovesTheRowsOfTheSheet(): void
    {
        $result = (new Writer())->open(Engine::fixture('merged.xlsx'), $this->path, static fn(WriteSession $book) => $book->replaceRows('Sheet1', Rows::numbers(0)));

        self::assertSameValue(self::saved(new WriteOutputSheet('Sheet1', false, null, null, 'replaceRows'), 4), $result);
        self::assertSame([], $this->read('Sheet1'));
    }

    public function testARowLongerThan64KiBIsSavedWhenThePolicyTakesIt(): void
    {
        $long = str_repeat('x', 25000);
        $result = (new Writer())->create($this->path, static function (WriteSession $book) use ($long): void {
            $book->addSheet('S');
            $book->rows('S', [[1], [$long, $long, $long], [3]]);
        });

        self::assertSameValue(self::saved(new WriteOutputSheet('S', true, 1, 3, null)), $result);
        self::assertSameValue([new Row(1, [1.0]), new Row(2, [$long, $long, $long]), new Row(3, [3.0])], $this->read('S'));
    }

    public function testARowLongerThanThePolicyTakesStopsTheSessionAndNoMoreRowIsRead(): void
    {
        $read = 0;
        $rows = [...array_fill(0, 50, [1]), [str_repeat('x', 2000)], ...array_fill(0, 5, [2])];
        $result = self::limited(1000)->create($this->path, static function (WriteSession $book) use ($rows, &$read): void {
            $book->addSheet('S');
            $book->rows('S', Rows::counted($rows, $read));
        });

        // Line 152: `create`, `addSheet`, 74 lines of spaces, the 50 rows, 74 lines of spaces, the long row.
        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the line is longer than the 1000 bytes an op may take',
            'error',
            ['reason' => 'too_large', 'op' => '', 'hint' => '1000'],
            ['line' => 152],
        ), 1, null), $result);
        self::assertSame(52, $read);
        self::assertFileDoesNotExist($this->path);
    }

    /** @return iterable<string, array{int, int, string, int}> the element refused, the line and the pointer of the diagnostic, and how many rows are read */
    public static function elements(): iterable
    {
        yield 'in the second op line' => [5000, 8, '/rows/1082/cells/0', 7771];
        yield 'the last row of the first op line' => [3916, 5, '/rows/3916/cells/0', 3918];
        yield 'the first row' => [0, 5, '/rows/0/cells/0', 3918];
        yield 'in the last op line' => [9999, 11, '/rows/2229/cells/0', 10000];
    }

    #[DataProvider('elements')]
    public function testTheItemCountsTheRowsOfAllTheOpLinesOfTheCallAndNoMoreRowIsRead(int $item, int $line, string $pointer, int $expected): void
    {
        $rows = iterator_to_array(Rows::numbers(10000), false);
        $rows[$item] = [['bogus' => 1]];
        $read = 0;
        $ended = false;
        $endedAtReturn = null;
        $asked = null;
        $result = (new Writer())->create($this->path, static function (WriteSession $book) use ($rows, &$read, &$ended, &$endedAtReturn, &$asked): void {
            $book->addSheet('Sheet1');
            $book->rows('Sheet1', Rows::counted($rows, $read, $ended));
            $endedAtReturn = $ended;
            $asked = $book->stopped();
        });

        self::assertSameValue(self::stopped(self::unknownKey($line, $pointer), 1, $item), $result);
        self::assertSame([$expected, true, true], [$read, $endedAtReturn, $asked]);
        self::assertFileDoesNotExist($this->path);
    }

    public function testAGeneratorTheCallerHoldsStaysAtTheRowThatCompletedTheOpLineTheEngineStoppedAt(): void
    {
        $read = 0;
        $ended = false;
        $rows = Rows::counted((static function (): \Generator {
            yield [['bogus' => 1]];
            yield from Rows::numbers(9, 1);
        })(), $read, $ended);
        self::limited(75)->create($this->path, static function (WriteSession $book) use ($rows): void {
            $book->addSheet('S');
            $book->rows('S', $rows);
        });

        self::assertSame([3, false, true, [2]], [$read, $ended, $rows->valid(), $rows->current()]);
    }

    public function testTheRowsOfAnIteratorAggregateAreNotAskedForOnceTheSessionHasStopped(): void
    {
        $rows = new class implements \IteratorAggregate {
            public int $asked = 0;

            /** @return \Generator<int, list<int>> */
            public function getIterator(): \Generator
            {
                $this->asked++;

                return Rows::numbers(1);
            }
        };
        (new Writer())->create($this->path, static function (WriteSession $book) use ($rows): void {
            $book->addSheet('S');
            $book->rows('S', $rows);
            $book->rawOp(['op' => 'addSheet']);
            $book->rows('S', $rows);
        });

        self::assertSame(1, $rows->asked);
    }

    public function testTheItemOfARowWithAKeyTheEngineDoesNotTakeAndOfARowItRefusesAsAWhole(): void
    {
        // Line 3518: `create`, `addSheet`, then 1171 lines of spaces before each of the three op lines.
        $result = self::limited(62)->create($this->path, static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', [[1], [2], [3], ['cells' => [], 'bogus' => 1]]);
        });
        self::assertSameValue(self::stopped(self::unknownKey(3518, '/rows/0/bogus'), 1, 3), $result);

        $result = self::limited(62)->create($this->path, static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', [[1], [2], ['row' => 1048576, 'cells' => [3]], [4]]);
        });
        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the op has a value that is out of range; it must be 1 to 1048576',
            'error',
            ['reason' => 'out_of_range', 'op' => 'rows', 'hint' => '1 to 1048576'],
            ['line' => 3518, 'pointer' => '/rows/0'],
        ), 1, 3), $result);
    }

    public function testThereIsNoItemForAFaultInTheColumnsForRawOpAndForAnOpBeforeTheRows(): void
    {
        $read = 0;
        $builds = [
            static fn(WriteSession $book) => $book->rows('S', [[1]], columns: [['type' => 'bogus']]),
            static fn(WriteSession $book) => $book->rawOp(['op' => 'rows', 'sheet' => 'S', 'rows' => [['cells' => [1]], ['cells' => [['bogus' => 1]]]]]),
            static function (WriteSession $book) use (&$read): void {
                $book->rawOp(['op' => 'addSheet']);
                $book->rows('S', Rows::counted([[1]], $read));
            },
        ];
        $found = [];
        foreach ($builds as $build) {
            $result = (new Writer())->create($this->path, static function (WriteSession $book) use ($build): void {
                $book->addSheet('S');
                $build($book);
            });
            $found[] = $result;
        }

        self::assertSameValue([
            self::stopped(new Diagnostic(
                'op_invalid',
                'a value of the op `rows` is not one its key takes',
                'error',
                ['reason' => 'unknown_value', 'op' => 'rows', 'hint' => ''],
                ['line' => 5, 'pointer' => '/columns/0/type'],
            ), 1, null),
            self::stopped(self::unknownKey(3, '/rows/1/cells/0'), 1, null),
            self::stopped(new Diagnostic(
                'op_invalid',
                'the op has no `name`',
                'error',
                ['reason' => 'required', 'op' => 'addSheet', 'hint' => 'name'],
                ['line' => 3, 'pointer' => ''],
            ), 1, null),
        ], $found);
        self::assertSame(0, $read);
    }

    /** @return iterable<string, array{bool}> whether the rows ask stopped() after the op */
    public static function asks(): iterable
    {
        yield 'the op is in one send with the next op line' => [false];
        yield 'the rows ask stopped()' => [true];
    }

    #[DataProvider('asks')]
    public function testAnOpOfTheRowsThatTheEngineRefusesIsTheStopAndTheRowsAreReadToTheNextOpLine(bool $asks): void
    {
        $answers = [];
        $read = 0;
        $result = self::limited(62)->create($this->path, static function (WriteSession $book) use ($asks, &$answers, &$read): void {
            $book->addSheet('S');
            $rows = (static function () use ($book, $asks, &$answers): \Generator {
                yield from Rows::numbers(3, 1);
                $book->rawOp(['op' => 'addSheet']);
                if ($asks) {
                    $answers[] = $book->stopped();
                }
                yield from Rows::numbers(100, 4);
            })();
            $book->rows('S', Rows::counted($rows, $read));
        });

        // Line 2346: `create`, `addSheet`, 1171 lines of spaces, the first two rows, 1171 lines of spaces, `addSheet`.
        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the op has no `name`',
            'error',
            ['reason' => 'required', 'op' => 'addSheet', 'hint' => 'name'],
            ['line' => 2346, 'pointer' => ''],
        ), 2, null), $result);
        self::assertSame([$asks ? [true] : [], 5], [$answers, $read]);
    }

    public function testARowRefusedInOneSendWithAnOpOfTheRowsIsTheStopAndItsItem(): void
    {
        $result = self::limited(75)->create($this->path, static function (WriteSession $book): void {
            $book->addSheet('S');
            $rows = (static function () use ($book): \Generator {
                yield from Rows::numbers(3, 1);
                $book->style('Head');
                yield [['bogus' => 1]];
            })();
            $book->rows('S', $rows);
        });

        // Line 1947: `create`, `addSheet`, 971 lines of spaces, the first two rows, 971 lines of spaces, `style`, the op line.
        self::assertSameValue(self::stopped(self::unknownKey(1947, '/rows/1/cells/0'), 1, 3), $result);
    }

    public function testAStopInARowMethodThatTheRowsCallIsItsCallAndItsItem(): void
    {
        $read = 0;
        $result = self::limited(62)->create($this->path, static function (WriteSession $book) use (&$read): void {
            $book->addSheet('S');
            $book->addSheet('T');
            $rows = (static function () use ($book): \Generator {
                yield from Rows::numbers(3, 1);
                $book->rows('T', [[9], [['bogus' => 1]]]);
                yield from Rows::numbers(100, 4);
            })();
            $book->rows('S', Rows::counted($rows, $read));
        });

        // Line 3519: `create`, two `addSheet`, then 1171 lines of spaces before each of the three op lines.
        self::assertSameValue(self::stopped(self::unknownKey(3519, '/rows/0/cells/0'), 3, 1), $result);
        self::assertSame(5, $read);
    }

    /** @return iterable<string, array{mixed}> the element that follows four rows */
    public static function failures(): iterable
    {
        yield 'a row that is no row' => ['no row'];
        yield 'an exception of the generator' => [new \DomainException('mine')];
    }

    #[DataProvider('failures')]
    public function testTheOpLinesSentBeforeAnExceptionAreSavedOnlyWhenBuildCatchesIt(mixed $fifth): void
    {
        $rows = static function () use ($fifth): \Generator {
            yield from Rows::numbers(4, 1);
            yield $fifth instanceof \Throwable ? throw $fifth : $fifth;
        };
        $write = static function (WriteSession $book) use ($rows): void {
            $book->addSheet('S');
            $book->rows('S', $rows());
        };
        $thrown = [];
        try {
            self::limited(62)->create($this->path, $write);
        } catch (\Exception $e) {
            $thrown[] = [$e::class, $e->getMessage()];
        }
        self::assertFileDoesNotExist($this->path);

        $result = self::limited(62)->create($this->path, static function (WriteSession $book) use ($write, &$thrown): void {
            try {
                $write($book);
            } catch (\Exception $e) {
                $thrown[] = [$e::class, $e->getMessage()];
            }
            $book->rows('S', [[7]]);
        });

        $expected = $fifth instanceof \Throwable
            ? [\DomainException::class, 'mine']
            : [\InvalidArgumentException::class, 'the value at "/rows/4" is of the type string, which is no row: a row is a list array of cells, or an array with "cells"'];
        self::assertSame([$expected, $expected], $thrown);
        self::assertSameValue(self::saved(new WriteOutputSheet('S', true, 1, 3, null)), $result);
        self::assertSameValue(self::numbered([1, 2, 7]), $this->read('S'));
    }

    public function testAnExceptionInTheSendOfAnOpLineIsThrownByTheRowMethodAndNothingIsSaved(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $streams = get_resources('stream');
        $seen = null;
        $thrown = null;
        try {
            self::limited(62)->create($this->path, static function (WriteSession $book) use ($streams, $interrupt, &$seen): void {
                $book->addSheet('S');
                $rows = (static function () use ($streams, $interrupt): \Generator {
                    yield from Rows::numbers(2, 1);
                    ThrowingFilter::interruptCliStartedAfter($streams, $interrupt);
                    yield from Rows::numbers(9, 3);
                })();
                try {
                    $book->rows('S', $rows);
                } catch (\RuntimeException $e) {
                    $seen = $e;
                }
            });
        } catch (ClosedException $e) {
            $thrown = [$e->getMessage(), $e->getPrevious()];
        }

        self::assertSame($interrupt, $seen);
        self::assertSame(['an exception interrupted the write session while it held or sent an op, so nothing is saved; run the whole write again', $interrupt], $thrown);
        self::assertFileDoesNotExist($this->path);
    }

    /** A writer whose lines may take `$bytes` bytes. */
    private static function limited(int $bytes): Writer
    {
        return new Writer(policy: ['max_ops_line_bytes' => $bytes]);
    }

    /** @return Result<WriteOutput> the ok result of a session that wrote rows to one sheet of a workbook of `$formats` cell formats */
    private static function saved(WriteOutputSheet $sheet, int $formats = 1): Result
    {
        return Result::ok(new WriteOutput(null, [$sheet], new WriteOutputStylesPart($formats, 0), [], null));
    }

    /** @return Result<WriteOutput> the failed result of a session that `$diagnostic` stopped */
    private static function stopped(Diagnostic $diagnostic, int $call, ?int $item): Result
    {
        return Result::failure([$diagnostic], null, new WriteOutput(null, [], null, [], new WriteOutputStop($call, $item)));
    }

    private static function unknownKey(int $line, string $pointer): Diagnostic
    {
        return new Diagnostic('op_invalid', 'the op has a key it does not take', 'error', ['reason' => 'unknown_key', 'op' => 'rows', 'hint' => ''], ['line' => $line, 'pointer' => $pointer]);
    }

    /**
     * @param list<int> $values
     *
     * @return list<Row> a row of one number for each of `$values`, numbered from `$first`
     */
    private static function numbered(array $values, int $first = 1): array
    {
        return array_map(static fn(int $i, int $value): Row => new Row($first + $i, [(float) $value]), array_keys($values), $values);
    }

    /** @return list<Row> the rows of the sheet `$name` of the workbook written */
    private function read(string $name): array
    {
        $rows = [];
        self::assertTrue(XlsxReader::open($this->path, static function (Book $book) use ($name, &$rows): void {
            $rows = iterator_to_array($book->sheet($name)->rows(), false);
        })->success);

        return $rows;
    }
}
