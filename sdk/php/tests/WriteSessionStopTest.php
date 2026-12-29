<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Cell;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * Which call of an op method the engine's real CLI stopped a session at, and
 * what the op methods do once it has.
 */
final class WriteSessionStopTest extends TestCase
{
    use Refusal;
    use SameValue;

    protected function setUp(): void
    {
        Engine::cli();
    }

    public function testStyleCellARowMethodAndACallThatThrewAreOneCallEach(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->style('Head');
            $book->rows('S', [[1], [2]]);
            $book->styleCell('S', 'A3', 'Head');
            self::assertRefused('the value at "/value" is NAN, which JSON has no number for', static fn() => $book->cell('S', 'A4', NAN));
            self::assertRefused('the value at "/rows/1/cells/0" is NAN, which JSON has no number for', static fn() => $book->rows('S', [[1], [NAN]]));
            self::assertRefused('the value at "/columns/0" is of the type string, but a column is an array such as [\'type\' => \'date\'], [] for a column that declares nothing', static fn() => $book->rows('S', [], columns: ['date']));
            try {
                $book->rows('S', (static fn(): \Generator => yield throw new \RuntimeException('mine'))());
            } catch (\RuntimeException) {
            }
            $book->renameSheet('None', 'T');
            $book->addSheet('Never');
        });

        self::assertSameValue(self::stopped(self::missing(12), 8), $result);
    }

    public function testACallThatPhpRefusesIsNotCounted(): void
    {
        $thrown = [];
        $line = 0;
        $result = (new Writer())->createBytes(static function (WriteSession $book) use (&$thrown, &$line): void {
            $line = __LINE__ + 2;
            $calls = [
                static fn() => $book->cell('S', 'A1'), // @phpstan-ignore arguments.count
                static fn() => $book->cell('S', 'A1', style: 'Head'), // @phpstan-ignore argument.missing
                static fn() => $book->addSheet('S', posision: 1), // @phpstan-ignore argument.unknown
                static fn() => $book->addSheet(1), // @phpstan-ignore argument.type
                static fn() => $book->rows('S', 'a'), // @phpstan-ignore argument.type
            ];
            foreach ($calls as $call) {
                try {
                    $call();
                } catch (\Error $e) {
                    $thrown[] = [$e::class, $e->getMessage()];
                }
            }
            $book->renameSheet('None', 'T');
        });

        $method = 'XlsxGraft\WriteSession::';
        $at = static fn(int $call): string => __FILE__.' on line '.($line + $call);
        self::assertSame([
            [\ArgumentCountError::class, "Too few arguments to function {$method}cell(), 2 passed in {$at(0)} and at least 3 expected"],
            [\ArgumentCountError::class, "{$method}cell(): Argument #3 (\$value) not passed"],
            [\Error::class, 'Unknown named parameter $posision'],
            [\TypeError::class, "{$method}addSheet(): Argument #1 (\$name) must be of type string, int given, called in {$at(3)}"],
            [\TypeError::class, "{$method}rows(): Argument #2 (\$rows) must be of type Traversable|array, string given, called in {$at(4)}"],
        ], $thrown);
        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the created workbook has no sheet yet; `addSheet` must add one before this op',
            'error',
            ['reason' => 'no_sheet_added', 'op' => 'renameSheet', 'hint' => 'addSheet'],
            ['line' => 2, 'pointer' => '/op'],
        ), 0), $result);
    }

    public function testTheStopAtARowIsTheCallOfTheRowMethodAndTheRow(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', [[1], [Cell::string('a', 'None')]]);
            $book->addSheet('Never');
        });

        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the op names a style that no earlier `style` op declared',
            'error',
            ['reason' => 'style_undeclared', 'op' => 'rows', 'hint' => ''],
            ['line' => 5, 'pointer' => '/rows/1/cells/0'],
        ), 1, 1), $result);
    }

    public function testARowThatAloneMakesALineTooLongStopsTheSessionAtNoItem(): void
    {
        $result = (new Writer(policy: ['max_ops_line_bytes' => 100]))->createBytes(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->rows('S', [[str_repeat('a', 100)]]);
        });

        self::assertSameValue(self::stopped(new Diagnostic(
            'op_invalid',
            'the line is longer than the 100 bytes an op may take',
            'error',
            ['reason' => 'too_large', 'op' => '', 'hint' => '100'],
            ['line' => 733],
        ), 1), $result);
    }

    public function testARowMethodSendsTheOpsHeldAndReadsNoRowOnceTheSessionHasStopped(): void
    {
        $read = [];
        $rows = static function (string $name) use (&$read): \Generator {
            $read[] = $name;
            yield [1];
        };
        $result = (new Writer())->createBytes(static function (WriteSession $book) use ($rows): void {
            $book->addSheet('S');
            $book->rows('S', $rows('before'));
            $book->renameSheet('None', 'T');
            $book->rows('S', $rows('after'));
            $book->appendRows('S', $rows('after'));
            $book->replaceRows('S', $rows('after'));
        });

        self::assertSame(['before'], $read);
        // Line 8: `create`, `addSheet`, two lines of spaces, `rows`, two lines of spaces, `renameSheet`.
        self::assertSameValue(self::stopped(self::missing(8), 2), $result);
    }

    public function testAnOpOfTheRowsThatStopsTheSessionIsTheCallOfTheStop(): void
    {
        $stopped = null;
        $result = (new Writer())->createBytes(static function (WriteSession $book) use (&$stopped): void {
            $book->addSheet('S');
            $rows = (static function () use ($book, &$stopped): \Generator {
                yield [1];
                $book->renameSheet('None', 'T');
                $stopped = $book->stopped();
                yield [2];
            })();
            $book->rows('S', $rows);
            $book->addSheet('Never');
        });

        self::assertTrue($stopped);
        // Line 5: `create`, `addSheet`, the two lines of spaces of the send before the rows, `renameSheet`.
        // Call 2: `rows` is call 1, though its op comes after the one its rows write.
        self::assertSameValue(self::stopped(self::missing(5), 2), $result);
    }

    public function testAnArgumentIsStillCheckedOnceTheSessionHasStopped(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->addSheet('S');
            $book->renameSheet('None', 'T');
            self::assertTrue($book->stopped());
            self::assertRefused('the value at "/name" is a string that is not UTF-8', static fn() => $book->addSheet("\xff"));
            self::assertRefused('the value at "/value" has the key at, which the method sets from its own argument: leave it out of the cell', static fn() => $book->cell('S', 'A1', ['at' => 'A1']));
            self::assertRefused('the value at "/columns/0" is of the type string, but a column is an array such as [\'type\' => \'date\'], [] for a column that declares nothing', static fn() => $book->rows('S', [], columns: ['date']));
            $book->rows('S', ['no row']);
        });

        self::assertSameValue(self::stopped(self::missing(3), 1), $result);
    }

    /** @return Result<WriteOutput> the failed result of a session that `$diagnostic` stopped at the call `$call` and the element `$item` of its rows */
    private static function stopped(Diagnostic $diagnostic, int $call, ?int $item = null): Result
    {
        return Result::failure([$diagnostic], null, new WriteOutput(null, [], null, [], new WriteOutputStop($call, $item)));
    }

    /** The diagnostic of a `renameSheet` op at line `$line` for the sheet `None`, which is not there. */
    private static function missing(int $line): Diagnostic
    {
        return new Diagnostic(
            'op_refused',
            'the workbook has no sheet of that name, letter case aside',
            'error',
            ['reason' => 'sheet_missing', 'op' => 'renameSheet', 'hint' => ''],
            ['line' => $line, 'pointer' => '/sheet'],
        );
    }
}
