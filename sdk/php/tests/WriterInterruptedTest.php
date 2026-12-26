<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\ClosedException;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\Tests\Support\Processes;
use XlsxGraft\Tests\Support\ThrowingFilter;
use XlsxGraft\Writer;
use XlsxGraft\WriteSession;

/**
 * A session of the engine's real CLI that an exception interrupts while the
 * package writes ops to the CLI, as an exception of a signal handler does.
 */
final class WriterInterruptedTest extends TestCase
{
    private const INTERRUPTED = 'an exception interrupted the write session while it held or sent an op, so nothing is saved; run the whole write again';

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

    public function testBuildGetsTheExceptionAndTheCallThrowsItWhenBuildDoesNotCatchIt(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $streams = get_resources('stream');
        try {
            (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use ($streams, $interrupt): void {
                $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
                ThrowingFilter::interruptCliStartedAfter($streams, $interrupt);
                $book->stopped();
                self::fail('stopped() returned');
            });
            self::fail('no exception');
        } catch (\RuntimeException $e) {
            self::assertSame($interrupt, $e);
        }
        $this->assertNothingLeft();
    }

    public function testABuildThatCatchesTheExceptionCanWriteNoMoreAndTheCallThrows(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $streams = get_resources('stream');
        $seen = [];
        try {
            (new Writer())->create("{$this->dir}/out.xlsx", static function (WriteSession $book) use ($streams, $interrupt, &$seen): void {
                $book->rawOp(['op' => 'addSheet', 'name' => 'S']);
                ThrowingFilter::interruptCliStartedAfter($streams, $interrupt);
                foreach ([static fn() => $book->stopped(), static fn() => $book->rawOp(['op' => 'addSheet', 'name' => 'T'])] as $call) {
                    try {
                        $call();
                    } catch (\RuntimeException $e) {
                        $seen[] = $e;
                    }
                }
                $seen[] = $book->stopped();
            });
            self::fail('no ClosedException');
        } catch (ClosedException $e) {
            self::assertSame([self::INTERRUPTED, $interrupt], [$e->getMessage(), $e->getPrevious()]);
        }

        self::assertCount(3, $seen);
        self::assertSame($interrupt, $seen[0]);
        self::assertInstanceOf(ClosedException::class, $seen[1]);
        self::assertSame([self::INTERRUPTED, $interrupt], [$seen[1]->getMessage(), $seen[1]->getPrevious()]);
        self::assertTrue($seen[2]);
        $this->assertNothingLeft();
    }

    private function assertNothingLeft(): void
    {
        self::assertSame([], glob("{$this->dir}/*"));
        self::assertSame([], Processes::withArgument($this->dir));
    }
}
