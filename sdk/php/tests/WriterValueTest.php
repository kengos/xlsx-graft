<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\Result;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * The value of the result of a write session, and where the session stopped,
 * from the entries of Writer with the engine's real CLI.
 */
final class WriterValueTest extends TestCase
{
    use SameValue;

    private string $dir;

    protected function setUp(): void
    {
        Engine::cli();
        $this->dir = Engine::tempDir();
    }

    protected function tearDown(): void
    {
        Engine::removeDir($this->dir);
    }

    public function testTheSheetsSayWhichWereAddedAndWhichRowsWereWritten(): void
    {
        $result = (new Writer())->open(Engine::fixture('pivot.xlsx'), "{$this->dir}/out.xlsx", static function (WriteSession $book): void {
            $book->rawOp(['op' => 'appendRows', 'sheet' => 'Data', 'rows' => [['cells' => ['a', 1]], ['cells' => ['b', 2]]]]);
            $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
        });

        self::assertSameValue(Result::ok(new WriteOutput(null, [
            new WriteOutputSheet('Pivot', false, null, null, null),
            new WriteOutputSheet('Data', false, 6, 7, 'appendRows'),
            new WriteOutputSheet('New', true, null, null, null),
        ], new WriteOutputStylesPart(5, 0), [], null)), $result);
    }

    public function testTheFindingsTheInputWorkbookHadTooAreCarriedDiagnostics(): void
    {
        $result = (new Writer())->openBytes((string) file_get_contents(Engine::fixture('macro.xlsm')), static function (): void {});

        $workbook = $result->value->workbook ?? '';
        self::assertStringStartsWith('PK', $workbook);
        self::assertSameValue(Result::ok(new WriteOutput(
            $workbook,
            [new WriteOutputSheet('Sheet1', false, null, null, null)],
            new WriteOutputStylesPart(1, 0),
            [self::partDenied('/xl/workbook.xml'), self::partDenied('/xl/vbaProject.bin')],
            null,
        )), $result);
    }

    public function testTheStopCountsTheCallsFrom0(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']);
            $book->rawOp(['op' => 'addSheet']);
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet2']);
        });

        self::assertSameValue(self::failed([self::noName(3)], new WriteOutputStop(1, null)), $result);
    }

    public function testTheStopCountsACallThatThrew(): void
    {
        $refused = null;
        $result = (new Writer())->createBytes(static function (WriteSession $book) use (&$refused): void {
            try {
                $book->rawOp(['v' => INF]);
            } catch (\InvalidArgumentException $e) {
                $refused = $e->getMessage();
            }
            $book->rawOp(['op' => 'addSheet']);
        });

        self::assertSame('the value at "/v" is INF, which JSON has no number for', $refused);
        self::assertSameValue(self::failed([self::noName(2)], new WriteOutputStop(1, null)), $result);
    }

    public function testTheStopCountsTheCallsOfTheSendsBeforeTheOneThatStopped(): void
    {
        $stopped = null;
        $result = (new Writer())->createBytes(static function (WriteSession $book) use (&$stopped): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']);
            $stopped = $book->stopped();
            $book->rawOp(['op' => 'addSheet']);
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet2']);
        });

        self::assertFalse($stopped);
        self::assertSameValue(self::failed([self::noName(5)], new WriteOutputStop(1, null)), $result);
    }

    public function testTheStopCountsTheCallsSentBeforeTheBuildReturned(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            for ($i = 0; $i < 3000; $i++) {
                $book->rawOp(['op' => 'addSheet', 'name' => "S{$i}"]);
            }
            $book->rawOp(['op' => 'addSheet']);
        });

        self::assertSameValue(self::failed([self::noName(3004)], new WriteOutputStop(3000, null)), $result);
    }

    public function testThereIsNoStopForAFaultTheEngineFindsWhenTheSessionEnds(): void
    {
        $result = (new Writer())->createBytes(static function (WriteSession $book): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']);
            $book->rawOp(['op' => 'merge', 'sheet' => 'Sheet1', 'range' => 'A1:B2']);
            $book->rawOp(['op' => 'merge', 'sheet' => 'Sheet1', 'range' => 'B2:C3']);
        });

        $overlap = new Diagnostic(
            'op_refused',
            'the range overlaps the range `A1:B2`, which is merged before it',
            'error',
            ['reason' => 'merge_overlap', 'op' => 'merge', 'hint' => 'A1:B2'],
            ['line' => 4, 'pointer' => '/range'],
        );
        self::assertSameValue(self::failed([$overlap], null), $result);
    }

    public function testThereIsNoStopForAnInputThatIsNotThere(): void
    {
        $result = (new Writer())->open("{$this->dir}/none.xlsx", "{$this->dir}/out.xlsx", static function (WriteSession $book): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'New']);
        });

        $error = new Diagnostic('io', "{$this->dir}/none.xlsx could not be opened: No such file or directory (os error 2)");
        self::assertSameValue(Result::failure([], $error, new WriteOutput(null, [], null, [], null)), $result);
    }

    public function testThereIsNoStopAtTheSaveLine(): void
    {
        $result = (new Writer(policy: ['max_ops_line_bytes' => 40]))->createBytes(
            static fn(WriteSession $book) => $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']),
            created: new \DateTimeImmutable('2026-01-02T03:04:05Z'),
            modified: new \DateTimeImmutable('2026-02-03T04:05:06Z'),
        );

        self::assertSameValue(self::failed([new Diagnostic(
            'op_invalid',
            'the line is longer than the 40 bytes an op may take',
            'error',
            ['reason' => 'too_large', 'op' => '', 'hint' => '40'],
            ['line' => 1802],
        )], null), $result);
    }

    public function testThereIsNoStopWhenTheWorkbookWrittenFailsVerification(): void
    {
        $stopped = null;
        $result = (new Writer())->createBytes(static function (WriteSession $book) use (&$stopped): void {
            $book->rawOp(['op' => 'addSheet', 'name' => 'Sheet1']);
            $book->rawOp(['op' => 'cell', 'sheet' => 'Sheet1', 'at' => 'A1', 'formula' => 'SEQUENCE(3)']);
            $stopped = $book->stopped();
        }, targets: ['excel 2016']);

        $unsupported = ['app' => 'excel', 'unsupported' => '2016', 'unverified' => '', 'requires' => ''];
        $function = new Diagnostic(
            'target_function_unsupported',
            'a formula calls SEQUENCE; targets lists excel versions that lack it (2016); where it is missing, if it is, the formula evaluates to #NAME?; 1 time(s), the first here',
            'error',
            ['name' => 'SEQUENCE', ...$unsupported, 'fallback' => 'name_error', 'count' => 1],
            ['part' => '/xl/worksheets/sheet2.xml', 'place' => 'A1'],
            ['kind' => 'template'],
            ['in' => 'workbook', 'text' => 'call a function other than SEQUENCE so the workbook works in excel'],
        );
        $feature = new Diagnostic(
            'target_feature_unsupported',
            'the workbook uses dynamic_array; targets lists excel versions that lack it (2016); where it is missing, if it is, it is a legacy array formula of a fixed size; in 1 part(s), the first here',
            'error',
            ['name' => 'dynamic_array', ...$unsupported, 'fallback' => 'legacy_array', 'count' => 1],
            ['part' => '/xl/metadata.xml'],
            ['kind' => 'template'],
            ['in' => 'workbook', 'text' => 'leave dynamic_array out of the workbook so it works in excel'],
        );
        self::assertFalse($stopped);
        self::assertSameValue(self::failed([$function, $feature], null), $result);
    }

    /**
     * A failed result: no workbook, sheet, styles part or carried diagnostic.
     *
     * @param list<Diagnostic> $diagnostics
     *
     * @return Result<WriteOutput>
     */
    private static function failed(array $diagnostics, ?WriteOutputStop $stop): Result
    {
        return Result::failure($diagnostics, null, new WriteOutput(null, [], null, [], $stop));
    }

    /** The diagnostic of an `addSheet` op without `name` at line `$line`. */
    private static function noName(int $line): Diagnostic
    {
        return new Diagnostic(
            'op_invalid',
            'the op has no `name`',
            'error',
            ['reason' => 'required', 'op' => 'addSheet', 'hint' => 'name'],
            ['line' => $line, 'pointer' => ''],
        );
    }

    private static function partDenied(string $part): Diagnostic
    {
        return new Diagnostic(
            'part_denied',
            'the part, or a relationship it declares, holds macro content, which is denied unless the template allows it',
            'error',
            ['kind' => 'macro'],
            ['part' => $part],
            ['kind' => 'default'],
            ['in' => 'template', 'list' => 'parts.allow', 'add' => 'macro'],
        );
    }
}
