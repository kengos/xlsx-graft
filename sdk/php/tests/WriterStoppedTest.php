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
use XlsxGraft\WriteOutputStylesPart;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * WriteSession::stopped() with the engine's real CLI: what it answers right
 * after an op, and that the ops of a stopped session are not sent.
 */
final class WriterStoppedTest extends TestCase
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

    public function testStoppedIsTrueRightAfterAnOpThatIsNotValidInEachOf300Sessions(): void
    {
        self::assertSame(300, $this->timesStopped(new Writer(), 300));
    }

    public function testStoppedIsFalseForValidOpsHoweverOftenItIsAskedAndTheSessionIsSaved(): void
    {
        $answers = [];
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$answers): void {
            for ($i = 0; $i < 100; $i++) {
                $book->rawOp(['op' => 'addSheet', 'name' => "S{$i}"]);
                $answers[] = $book->stopped();
            }
        });

        self::assertSame(array_fill(0, 100, false), $answers);
        self::assertTrue($result->success);
        self::assertFileExists("{$this->dir}/out.xlsx");
    }

    public function testStoppedAnswersUnderAPolicyThatTakesLinesOf100Bytes(): void
    {
        $writer = new Writer(policy: ['max_ops_line_bytes' => 100]);

        self::assertSame(20, $this->timesStopped($writer, 20));
        $answers = [];
        $result = $writer->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$answers): void {
            $answers[] = $book->stopped();
            $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
            $answers[] = $book->stopped();
        });
        self::assertSame([false, false], $answers);
        self::assertSameValue(Result::ok(new WriteOutput(null, [new WriteOutputSheet('S', true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null)), $result);
    }

    public function testStoppedIsTrueUnderAPolicyThatTakesLinesOf1Byte(): void
    {
        $stopped = null;
        $result = (new Writer(policy: ['max_ops_line_bytes' => 1]))->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$stopped): void {
            $stopped = $book->stopped();
        });

        self::assertTrue($stopped);
        self::assertSameValue(Result::failure([new Diagnostic(
            'op_invalid',
            'the line is longer than the 1 bytes an op may take',
            'error',
            ['reason' => 'too_large', 'op' => '', 'hint' => '1'],
            ['line' => 1],
        )], null, new WriteOutput(null, [], null, [], null)), $result);
    }

    public function testAnOpAfterTheSessionStoppedIsCheckedButNotSent(): void
    {
        $refused = null;
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use (&$refused): void {
            $book->rawOp(['op' => 'nope']);
            self::assertTrue($book->stopped());
            $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
            try {
                $book->rawOp(['op' => NAN]);
            } catch (\InvalidArgumentException $e) {
                $refused = $e->getMessage();
            }
            self::assertTrue($book->stopped());
        });

        self::assertSame('the value at "/op" is NAN, which JSON has no number for', $refused);
        self::assertTrue($result->failed());
        self::assertCount(1, $result->diagnostics);
        self::assertSame(['op_invalid', 2], [$result->diagnostics[0]->code, $result->diagnostics[0]->location['line'] ?? null]);
    }

    public function testABuildThatNeverAsksGoesOnToItsEndAndTheResultHoldsTheFirstFaultAlone(): void
    {
        $result = (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book): void {
            $book->rawOp(['op' => 'nope']);
            for ($i = 0; $i < 20000; $i++) {
                $book->rawOp(['op' => 'addSheet', 'name' => "S{$i}"]);
            }
        });

        self::assertCount(1, $result->diagnostics);
        self::assertSame(2, $result->diagnostics[0]->location['line'] ?? null);
        self::assertFileDoesNotExist("{$this->dir}/out.xlsx");
    }

    /** How many of `$times` sessions answer true right after an op that is not valid. */
    private function timesStopped(Writer $writer, int $times): int
    {
        $stopped = 0;
        for ($i = 0; $i < $times; $i++) {
            $writer->create("{$this->dir}/never.xlsx", static function (WriteSession $book) use (&$stopped): void {
                $book->rawOp(['op' => 'addSheet']);
                $stopped += (int) $book->stopped();
            });
        }

        return $stopped;
    }
}
