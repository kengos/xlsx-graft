<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\ClosedException;
use XlsxGraft\OpSender;
use XlsxGraft\OwnProcess;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\Rows;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\Tests\Support\WrittenStream;
use XlsxGraft\WriteHandle;
use XlsxGraft\WritePipe;
use XlsxGraft\WriteSession;

/**
 * The row methods with rows that take more than one op: what is in each send,
 * seen by a CLI that records its input, and what is read of the rows before.
 */
final class WriteSessionRowChunksTest extends TestCase
{
    use Refusal;

    private const CREATE = '{"op":"create"}';

    private const ADD = '{"op":"addSheet","name":"S"}';

    private const SAVE = '{"op":"save"}';

    /** How many lines of spaces alone follow a send when a line may take 62 bytes. */
    private const BLANK_62 = 1171;

    public function test100000RowsAreSentInOpLinesOfAtMost65536BytesEachInASendOfItsOwn(): void
    {
        $sends = WriteCli::sends(static function (WriteSession $book): void {
            $book->addSheet('Sheet1');
            $book->rows('Sheet1', Rows::numbers(100000), columns: [['type' => 'number']]);
        });

        self::assertCount(30, $sends);
        self::assertSame([[self::CREATE, '{"op":"addSheet","name":"Sheet1"}'], 2], $sends[0]);
        self::assertSame([[self::SAVE], 0], $sends[29]);
        $sends = array_slice($sends, 1, 28);
        self::assertSame(array_fill(0, 28, 1), array_map(static fn(array $send): int => count($send[0]), $sends));
        self::assertSame(array_fill(0, 28, 2), array_column($sends, 1));
        $lines = array_merge(...array_column($sends, 0));
        self::assertSame(65536, max(0, ...array_map(strlen(...), $lines)));
        $head = '{"op":"rows","sheet":"Sheet1","columns":[{"type":"number"}],"rows":[{"cells":[';
        self::assertSame([], array_filter($lines, static fn(string $line): bool => !str_starts_with($line, $head)));
        self::assertSame([[0, 3916], [3916, 3851], [7767, 3761]], array_slice(Rows::firstCellsAndSizes($lines), 0, 3));
        self::assertSame(range(0, 99999), array_merge(...array_map(Rows::numbersOf(...), $lines)));
    }

    public function testNoMoreRowsAreHeldOf100000RowsThanOf10000(): void
    {
        $measured = static function (int $count): array {
            $sent = 0;
            $largest = 0;
            $most = 0;
            $book = self::session(static function (string $data) use (&$sent, &$largest): int {
                $sent += substr_count($data, '{"cells":');
                $largest = max($largest, strlen($data));

                return strlen($data);
            }, 65536);
            $rows = static function () use ($count, &$sent, &$most): \Generator {
                foreach (Rows::numbers($count) as $i => $row) {
                    $most = max($most, $i + 1 - $sent);
                    yield $row;
                }
            };
            $book->rows('S', $rows());

            return [$most, $largest <= 65536 + 1 + 73730, $sent];
        };

        // The 3,918 rows of the first op line and the row that completed it.
        self::assertSame([[3919, true, 10000], [3919, true, 100000]], [$measured(10000), $measured(100000)]);
    }

    /** @return iterable<string, array{int, list<list<int>>}> the policy's limit, and the rows of each op line */
    public static function limits(): iterable
    {
        yield 'two rows are as long as the limit' => [62, [[1, 2], [3, 4], [5]]];
        yield 'two rows are one byte longer than the limit' => [61, [[1], [2], [3], [4], [5]]];
        yield 'three rows are as long as the limit' => [76, [[1, 2, 3], [4, 5]]];
        yield 'no row fits, though the engine would refuse the lines' => [40, [[1], [2], [3], [4], [5]]];
    }

    /** @param list<list<int>> $rows */
    #[DataProvider('limits')]
    public function testTheRowsAreSplitByTheMaxOpsLineBytesOfThePolicy(int $limit, array $rows): void
    {
        $lines = WriteCli::sent(static fn(WriteSession $book) => $book->rows('S', Rows::numbers(5, 1)), ['max_ops_line_bytes' => $limit]);

        self::assertSame([self::CREATE, ...array_map(static fn(array $numbers): string => Rows::op(Rows::cells(...$numbers)), $rows), self::SAVE], $lines);
    }

    public function testAPolicyThatTakesLongerLinesThan64KiBSplitsAsNoPolicyDoes(): void
    {
        $build = static fn(WriteSession $book) => $book->rows('Sheet1', Rows::numbers(10000));
        $lines = WriteCli::sent($build);

        self::assertSame([[0, 3918], [3918, 3852], [7770, 2230]], Rows::firstCellsAndSizes(array_slice($lines, 1, -1)));
        self::assertSame($lines, WriteCli::sent($build, ['max_ops_line_bytes' => 1000000]));
    }

    public function testEachOpLineHasTheNameAndTheColumnsOfTheCall(): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book): void {
            $book->rows('S', Rows::numbers(9, 1), columns: [['type' => 'number']]);
            $book->appendRows('S', Rows::numbers(6, 1), columns: [[]]);
            $book->replaceRows('S', Rows::numbers(7, 1));
        }, ['max_ops_line_bytes' => 120]);

        self::assertSame([
            self::CREATE,
            '{"op":"rows","sheet":"S","columns":[{"type":"number"}],"rows":['.Rows::cells(1, 2, 3, 4).']}',
            '{"op":"rows","sheet":"S","columns":[{"type":"number"}],"rows":['.Rows::cells(5, 6, 7, 8).']}',
            '{"op":"rows","sheet":"S","columns":[{"type":"number"}],"rows":['.Rows::cells(9).']}',
            '{"op":"appendRows","sheet":"S","columns":[{}],"rows":['.Rows::cells(1, 2, 3, 4).']}',
            '{"op":"appendRows","sheet":"S","columns":[{}],"rows":['.Rows::cells(5, 6).']}',
            Rows::op(Rows::cells(1, 2, 3, 4, 5), op: 'replaceRows'),
            Rows::op(Rows::cells(6, 7), op: 'replaceRows'),
            self::SAVE,
        ], $lines);
    }

    public function testARowThatAloneIsLongerThanTheLimitIsSentAlone(): void
    {
        $long = str_repeat('x', 100);
        $lines = WriteCli::sent(static fn(WriteSession $book) => $book->rows('S', [[$long], [1], [2], [$long], [$long], [3]]), ['max_ops_line_bytes' => 62]);

        $alone = Rows::op("{\"cells\":[\"{$long}\"]}");
        self::assertSame([self::CREATE, $alone, Rows::op(Rows::cells(1, 2)), $alone, $alone, Rows::op(Rows::cells(3)), self::SAVE], $lines);
    }

    public function testTheLastOpLineAndTheOneOfNoRowsAreEachInASendOfTheirOwn(): void
    {
        $sends = WriteCli::sends(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', Rows::numbers(3, 1));
            $book->rows('S', Rows::numbers(0));
            $book->rows('S', []);
            $book->style('Head');
        }, ['max_ops_line_bytes' => 62]);

        self::assertSame([
            [[self::CREATE, self::ADD], self::BLANK_62],
            [[Rows::op(Rows::cells(1, 2))], self::BLANK_62],
            [[Rows::op(Rows::cells(3))], self::BLANK_62],
            [[Rows::op('')], self::BLANK_62],
            [[Rows::op('')], self::BLANK_62],
            [['{"op":"style","name":"Head"}'], self::BLANK_62],
            [[self::SAVE], 0],
        ], $sends);
    }

    /** @return iterable<string, array{callable(): \Generator<int, mixed>, array{class-string, string}}> */
    public static function failures(): iterable
    {
        yield 'a row that is no row' => [static function (): \Generator {
            yield from Rows::numbers(4, 1);
            yield 'no row';
            yield [6];
        }, [\InvalidArgumentException::class, 'the value at "/rows/4" is of the type string, which is no row: a row is a list array of cells, or an array with "cells"']];
        yield 'the generator itself' => [static function (): \Generator {
            yield from Rows::numbers(4, 1);
            throw new \DomainException('mine');
        }, [\DomainException::class, 'mine']];
    }

    /**
     * @param callable(): \Generator<int, mixed> $rows
     * @param array{class-string, string} $expected
     */
    #[DataProvider('failures')]
    public function testAnExceptionInTheMiddleOfTheRowsLeavesTheOpLinesSentAndDropsTheOneNotComplete(callable $rows, array $expected): void
    {
        $thrown = null;
        $sends = WriteCli::sends(static function (WriteSession $book) use ($rows, &$thrown): void {
            $book->addSheet('S');
            try {
                $book->rows('S', $rows());
            } catch (\Exception $e) {
                $thrown = [$e::class, $e->getMessage()];
            }
            $book->rows('S', [[7]]);
        }, ['max_ops_line_bytes' => 62]);

        self::assertSame($expected, $thrown);
        self::assertSame([
            [[self::CREATE, self::ADD], self::BLANK_62],
            [[Rows::op(Rows::cells(1, 2))], self::BLANK_62],
            [[Rows::op(Rows::cells(7))], self::BLANK_62],
            [[self::SAVE], 0],
        ], $sends);
    }

    /** @return iterable<string, array{bool, list<list<string>>}> whether the rows ask stopped(), and the lines of the sends after the first op line */
    public static function opsOfTheRows(): iterable
    {
        $style = '{"op":"style","name":"Head"}';
        yield 'in one send with the next op line' => [false, [[$style, Rows::op(Rows::cells(3, 4))]]];
        yield 'in a send of its own when the rows ask stopped()' => [true, [[$style], [Rows::op(Rows::cells(3, 4))]]];
    }

    /** @param list<list<string>> $between */
    #[DataProvider('opsOfTheRows')]
    public function testAnOpThatTheRowsWriteIsSentAfterTheOpLinesSentAndBeforeTheOneNotComplete(bool $asks, array $between): void
    {
        $answers = [];
        $sends = WriteCli::sends(static function (WriteSession $book) use ($asks, &$answers): void {
            $rows = (static function () use ($book, $asks, &$answers): \Generator {
                yield from Rows::numbers(3, 1);
                $book->style('Head');
                if ($asks) {
                    $answers[] = $book->stopped();
                }
                yield from Rows::numbers(2, 4);
            })();
            $book->rows('S', $rows);
        }, ['max_ops_line_bytes' => 62]);

        self::assertSame($asks ? [false] : [], $answers);
        self::assertSame([
            [[self::CREATE], self::BLANK_62],
            [[Rows::op(Rows::cells(1, 2))], self::BLANK_62],
            ...array_map(static fn(array $lines): array => [$lines, self::BLANK_62], $between),
            [[Rows::op(Rows::cells(5))], self::BLANK_62],
            [[self::SAVE], 0],
        ], $sends);
    }

    public function testTheRowsMayCallARowMethodWhoseOpLinesAreSentBeforeTheOneNotComplete(): void
    {
        $sends = WriteCli::sends(static function (WriteSession $book): void {
            $rows = (static function () use ($book): \Generator {
                yield from Rows::numbers(3, 1);
                $book->rows('T', Rows::numbers(3, 7));
                yield [4];
            })();
            $book->rows('S', $rows);
        }, ['max_ops_line_bytes' => 62]);

        self::assertSame([
            [[self::CREATE], self::BLANK_62],
            [[Rows::op(Rows::cells(1, 2))], self::BLANK_62],
            [[Rows::op(Rows::cells(7, 8), 'T')], self::BLANK_62],
            [[Rows::op(Rows::cells(9), 'T')], self::BLANK_62],
            [[Rows::op(Rows::cells(3, 4))], self::BLANK_62],
            [[self::SAVE], 0],
        ], $sends);
    }

    public function testAGeneratorThatGivesItselfToARowMethodThrowsWhatPhpThrows(): void
    {
        $thrown = [];
        $lines = WriteCli::sent(static function (WriteSession $book) use (&$thrown): void {
            /** @var iterable<mixed> $rows */
            $rows = [];
            $make = static function (bool $first) use ($book, &$rows, &$thrown): \Generator {
                $first || yield [1];
                try {
                    $book->rows('T', $rows);
                } catch (\Throwable $e) {
                    $thrown[] = [$e::class, $e->getMessage()];
                }
                yield [2];
            };
            foreach ([true, false] as $first) {
                $rows = $make($first);
                $book->rows('S', $rows);
            }
        });

        self::assertSame([
            [\Error::class, 'Cannot resume an already running generator'],
            [\Exception::class, 'Cannot rewind a generator that was already run'],
        ], $thrown);
        self::assertSame([self::CREATE, Rows::op(Rows::cells(2)), Rows::op(Rows::cells(1, 2)), self::SAVE], $lines);
    }

    public function testTheSameGeneratorGivenTwiceThrowsWhatPhpThrowsTheSecondTime(): void
    {
        $thrown = null;
        $lines = WriteCli::sent(static function (WriteSession $book) use (&$thrown): void {
            $rows = Rows::numbers(3, 1);
            $book->rows('S', $rows);
            try {
                $book->rows('S', $rows);
            } catch (\Exception $e) {
                $thrown = [$e::class, $e->getMessage()];
            }
        }, ['max_ops_line_bytes' => 62]);

        self::assertSame([\Exception::class, 'Cannot traverse an already closed generator'], $thrown);
        self::assertSame([self::CREATE, Rows::op(Rows::cells(1, 2)), Rows::op(Rows::cells(3)), self::SAVE], $lines);
    }

    public function testAWarningOfTheRowsReachesTheCallersErrorHandler(): void
    {
        $warnings = [];
        set_error_handler(static function (int $level, string $message) use (&$warnings): bool {
            $warnings[] = $message;

            return true;
        });
        try {
            $rows = (static function (): \Generator {
                foreach (Rows::numbers(5, 1) as $row) {
                    trigger_error("of row {$row[0]}", E_USER_WARNING);
                    yield $row;
                }
            })();
            WriteCli::sent(static fn(WriteSession $book) => $book->rows('S', $rows), ['max_ops_line_bytes' => 62]);
        } finally {
            restore_error_handler();
        }

        self::assertSame(['of row 1', 'of row 2', 'of row 3', 'of row 4', 'of row 5'], $warnings);
    }

    public function testAnExceptionInTheSendOfAnOpLineInterruptsTheSessionAndNoOpLineIsSentTwice(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $received = [];
        $book = self::session(static function (string $data) use (&$received, $interrupt): int {
            $received[] = array_values(array_filter(explode("\n", $data), static fn(string $line): bool => trim($line, ' ') !== ''));

            return count($received) === 2 ? throw $interrupt : strlen($data);
        }, 62);
        $read = 0;

        self::assertSame($interrupt, self::thrown(static function () use ($book, &$read): void {
            $book->rows('S', Rows::counted(Rows::numbers(9, 1), $read));
        }));
        foreach ([static fn() => $book->style('Head'), static fn() => $book->rows('S', [[1]])] as $use) {
            self::assertInterrupted($interrupt, $use);
        }
        self::assertTrue($book->stopped());
        self::assertSame(3, $read);
        self::assertSame([['first'], [Rows::op(Rows::cells(1, 2))]], $received);
    }

    public function testRowsThatCatchTheExceptionThatInterruptedTheSessionEndAtTheNextOpLine(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $sends = 0;
        $book = self::session(static function (string $data) use (&$sends, $interrupt): int {
            return ++$sends === 3 ? throw $interrupt : strlen($data);
        }, 62);
        $seen = [];
        $read = 0;
        $rows = (static function () use ($book, &$seen): \Generator {
            yield from Rows::numbers(3, 1);
            $book->style('Head');
            $seen[] = self::thrown($book->stopped(...));
            $seen[] = $book->stopped();
            yield from Rows::numbers(9, 4);
        })();

        self::assertInterrupted($interrupt, static function () use ($book, $rows, &$read): void {
            $book->rows('S', Rows::counted($rows, $read));
        });
        self::assertSame([$interrupt, true], $seen);
        self::assertSame([5, 3], [$read, $sends]);
    }

    /** A session over a stream that takes what `$takes` returns, whose lines may take `$limit` bytes. */
    private static function session(\Closure $takes, int $limit): WriteSession
    {
        return new WriteSession(new OpSender(new WriteHandle(new WritePipe(WrittenStream::open($takes), $limit, new OwnProcess(OwnProcess::WRITE_SESSION)), 'first'), $limit));
    }

    private static function thrown(callable $call): ?\Throwable
    {
        try {
            $call();
        } catch (\Throwable $e) {
            return $e;
        }

        return null;
    }

    private static function assertInterrupted(\Throwable $interrupt, callable $call): void
    {
        $thrown = self::thrown($call);
        self::assertInstanceOf(ClosedException::class, $thrown);
        self::assertSame(
            ['an exception interrupted the write session while it held or sent an op, so nothing is saved; run the whole write again', $interrupt],
            [$thrown->getMessage(), $thrown->getPrevious()],
        );
    }
}
