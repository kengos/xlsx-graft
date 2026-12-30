<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\ClosedException;
use XlsxGraft\LineOrigin;
use XlsxGraft\OwnProcess;
use XlsxGraft\Tests\Support\WrittenStream;
use XlsxGraft\WriteHandle;
use XlsxGraft\WritePipe;

/**
 * WriteHandle and WritePipe over a stream the test controls: every byte they
 * write, when they write it, and what they make of a write that fails or
 * throws.
 */
final class WriteHandleTest extends TestCase
{
    /** @var resource the stream that stands for the standard input of the CLI */
    private $stream;

    /** The handle that a write uses while it sends. */
    private WriteHandle $sending;

    public function testTheLinesAreHeldUntilStoppedIsAskedAndSentWithBlankLinesAfterThem(): void
    {
        $handle = $this->handle();
        $handle->line('a', $handle->nextNumber());
        self::assertSame('', WrittenStream::$written);

        self::assertFalse($handle->stopped());
        self::assertSame("first\na\n".self::blank(), WrittenStream::$written);
        self::assertFalse($handle->stopped());
        self::assertSame(1, WrittenStream::$calls, 'nothing is written when no line is held');
    }

    public function testTheLinesAreSentWhenTheyReach64KiBWithTheirLineBreaks(): void
    {
        $handle = $this->handle();
        $handle->line(str_repeat('a', 65536 - 6 - 2), 0);
        self::assertSame(0, WrittenStream::$calls);
        $handle->line('', 1);
        self::assertSame(1, WrittenStream::$calls);
        self::assertSame("first\n".str_repeat('a', 65528)."\n\n".self::blank(), WrittenStream::$written);
    }

    public function testFinishSendsTheLinesHeldThenTheSaveLineWithNoBlankLineAfterIt(): void
    {
        $handle = $this->handle();
        $handle->line('a', 0);
        $handle->finish('save');

        self::assertSame("first\na\n".self::blank()."save\n", WrittenStream::$written);
    }

    public function testFinishSendsNoSaveLineWhenTheSendBeforeItFails(): void
    {
        $handle = $this->handle(static fn(string $data): int => 0);
        $handle->finish('save');

        self::assertSame(1, WrittenStream::$calls);
    }

    public function testAWriteToAPipeWhoseReaderIsGoneStopsTheSession(): void
    {
        $handle = self::brokenHandle();
        self::assertTrue($handle->stopped());
        $handle->line('a', 0);
        self::assertTrue($handle->stopped());
        $handle->finish('save');
    }

    /** @return iterable<string, array{\Closure(string): int}> */
    public static function writesThatTakeNoMore(): iterable
    {
        yield 'a write that takes no byte' => [static fn(string $data): int => 0];
        yield 'a write that takes some bytes, then one that takes none' => [static fn(string $data): int => strlen($data) > 73730 ? 10 : 0];
    }

    /** @param \Closure(string): int $takes */
    #[DataProvider('writesThatTakeNoMore')]
    public function testAWriteThatTakesNoMoreStopsTheSessionAndNothingIsWrittenAfterIt(\Closure $takes): void
    {
        $handle = $this->handle($takes);
        $handle->line('a', 0);
        self::assertTrue($handle->stopped());
        $calls = WrittenStream::$calls;
        $handle->line(str_repeat('b', 70000), 1);
        self::assertTrue($handle->stopped());
        $handle->finish('save');

        self::assertSame($calls, WrittenStream::$calls);
    }

    public function testAWriteThatIsCutShortIsContinuedWithTheRest(): void
    {
        // fwrite() returns the bytes taken before a write of 0 bytes, so each
        // second call here makes one fwrite() return less than it was given.
        $call = 0;
        $handle = $this->handle(static function (string $data) use (&$call): int {
            return ++$call % 2 === 0 ? 0 : min(30000, strlen($data));
        });
        $handle->line('a', 0);

        self::assertFalse($handle->stopped());
        self::assertSame("first\na\n".self::blank(), WrittenStream::$written);
    }

    public function testAWriteThatASignalInterruptedBeforeItTookAByteIsTriedAgain(): void
    {
        $handle = $this->handle(static fn(string $data): ?int => WrittenStream::$calls <= 2 ? null : strlen($data));
        $handle->line('a', 0);

        self::assertFalse($handle->stopped());
        self::assertSame([3, "first\na\n".self::blank()], [WrittenStream::$calls, WrittenStream::$written]);
    }

    public function testTheErrorOfAnEarlierSessionDoesNotStopTheSession(): void
    {
        self::assertTrue(self::brokenHandle()->stopped());
        $handle = $this->handle(static fn(string $data): ?int => WrittenStream::$calls <= 2 ? null : strlen($data));

        self::assertFalse($handle->stopped());
    }

    public function testASessionUsedWhileItSendsAnswersWhatItKnowsAndRefusesAnOp(): void
    {
        $seen = [];
        $handle = $this->handle(function (string $data) use (&$seen): int {
            $handle = $this->sending;
            $seen[] = $handle->stopped();
            foreach ([$handle->nextNumber(...), static fn() => $handle->line('b', 1), static fn() => $handle->finish('save')] as $use) {
                $seen[] = self::closed($use);
            }

            return strlen($data);
        });
        $this->sending = $handle;
        $handle->line('a', $handle->nextNumber());

        self::assertFalse($handle->stopped());
        $refused = ['the write session is holding or sending an op, so another cannot be written now: a signal handler must not write ops', null];
        self::assertSame([false, $refused, $refused, $refused], $seen);
        self::assertSame([1, "first\na\n".self::blank()], [WrittenStream::$calls, WrittenStream::$written]);
        self::assertSame(1, $handle->nextNumber());
    }

    /** @return iterable<string, array{int, int, int}> the limit of a line, how many blank lines are sent and the length of the last */
    public static function lineLimits(): iterable
    {
        yield '64 KiB' => [65536, 2, 8192];
        yield '10000 bytes' => [10000, 8, 3722];
        yield 'a limit that leaves one byte for the last line' => [4336, 18, 0];
        yield 'half of the bytes sent' => [36864, 2, 36864];
        yield '100 bytes' => [100, 730, 100];
        yield '1 byte' => [1, 36865, 1];
    }

    #[DataProvider('lineLimits')]
    public function testTheBlankLinesAre73730BytesAndNoneIsLongerThanTheLimit(int $limit, int $count, int $last): void
    {
        $pipe = new WritePipe(WrittenStream::open(), $limit, new OwnProcess(OwnProcess::WRITE_SESSION));
        self::assertTrue($pipe->send("a\n"));

        self::assertStringStartsWith("a\n", WrittenStream::$written);
        $blank = substr(WrittenStream::$written, 2);
        self::assertSame(73730, strlen($blank));
        self::assertSame('', trim($blank, " \n"));
        self::assertStringEndsWith("\n", $blank);
        $lengths = array_map(strlen(...), explode("\n", substr($blank, 0, -1)));
        self::assertSame([$count, $count, $limit, $last], [$pipe->blankLines, count($lengths), max($lengths), $lengths[$count - 1]]);
    }

    public function testOriginAtGivesTheCallThatWroteALineOfTheSendTheSessionStoppedIn(): void
    {
        $sends = 0;
        $handle = $this->handle(static function (string $data) use (&$sends): int {
            return ++$sends === 1 ? strlen($data) : 0;
        });
        self::assertSame(0, $handle->nextNumber());
        $handle->line('a', 0);
        self::assertFalse($handle->stopped());
        self::assertNull($handle->originAt(2), 'no send has stopped the session');
        self::assertSame(1, $handle->nextNumber());
        self::assertSame(2, $handle->nextNumber());
        $handle->line('b', 1);
        $handle->line('c', 2);
        $handle->line('d', 2);
        self::assertTrue($handle->stopped());

        // Line 1 is the first line, 2 is `a`, 3 and 4 are blank, and `b` is 5.
        self::assertSame([null, null, null, null, 1, 2, 2, null], array_map(static fn(int $line): ?int => $handle->originAt($line)?->call, range(1, 8)));
    }

    public function testOriginAtGivesTheFirstItemOfALineOfTheSendTheSessionStoppedInAlone(): void
    {
        $sends = 0;
        $handle = $this->handle(static function (string $data) use (&$sends): int {
            return ++$sends === 1 ? strlen($data) : 0;
        });
        $handle->line('a', 0, 0);
        self::assertFalse($handle->stopped());
        $handle->line('b', 1);
        $handle->line('c', 0, 3916);
        self::assertTrue($handle->stopped());

        // Line 1 is the first line, 2 is `a` of the send before, 3 and 4 are blank.
        self::assertEquals([null, null, null, null, new LineOrigin(1, null), new LineOrigin(0, 3916), null], array_map($handle->originAt(...), range(1, 7)));
    }

    public function testOriginAtGivesNoCallForTheFirstLineOfTheSession(): void
    {
        $handle = $this->handle(static fn(string $data): int => 0);
        $handle->line('a', 0);
        $handle->finish('save');

        self::assertSame([null, 0, null], array_map(static fn(int $line): ?int => $handle->originAt($line)?->call, [1, 2, 3]));
    }

    public function testAnExceptionOfTheWriteInterruptsTheSession(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $handle = $this->handle(static fn(string $data): int => throw $interrupt);
        try {
            $handle->line(str_repeat('a', 65536), $handle->nextNumber());
            self::fail('no exception');
        } catch (\RuntimeException $e) {
            self::assertSame($interrupt, $e);
        }

        $message = 'an exception interrupted the write session while it held or sent an op, so nothing is saved; run the whole write again';
        foreach ([$handle->nextNumber(...), static fn() => $handle->line('b', 1), static fn() => $handle->finish('save')] as $use) {
            self::assertSame([$message, $interrupt], self::closed($use));
        }
        self::assertTrue($handle->stopped());
        self::assertSame(1, WrittenStream::$calls);

        $handle->close();
        self::assertSame(['the write session has ended: use it only inside build', null], self::closed($handle->stopped(...)));
    }

    public function testAnExceptionAfterTheWriteTookTheLinesInterruptsTheSessionTooAndNoLineIsSentAgain(): void
    {
        $interrupt = new \RuntimeException('of a signal handler');
        $handle = $this->handle(static function (string $data) use ($interrupt): int {
            WrittenStream::$written .= $data;

            throw $interrupt;
        });
        try {
            $handle->finish('save');
            self::fail('no exception');
        } catch (\RuntimeException $e) {
            self::assertSame($interrupt, $e);
        }
        $handle->close();

        self::assertSame("first\n".self::blank(), WrittenStream::$written);
    }

    public function testASessionThatEndedTakesNoMoreAndItsStreamIsClosedOnce(): void
    {
        $closed = $this->handle();
        $stream = $this->stream;
        $closed->close();
        $closed->close();
        self::assertFalse(is_resource($stream));

        $finished = $this->handle();
        $finished->finish('save');
        foreach ([$closed, $finished] as $handle) {
            foreach ([$handle->nextNumber(...), $handle->stopped(...), static fn() => $handle->line('a', 0), static fn() => $handle->finish('save')] as $use) {
                self::assertSame(['the write session has ended: use it only inside build', null], self::closed($use));
            }
        }
        self::assertSame("first\n".self::blank()."save\n", WrittenStream::$written);
    }

    /** @param (\Closure(string): (int|null))|null $takes as {@see WrittenStream::$takes} */
    private function handle(?\Closure $takes = null): WriteHandle
    {
        $this->stream = WrittenStream::open($takes);

        return new WriteHandle(new WritePipe($this->stream, 65536, new OwnProcess(OwnProcess::WRITE_SESSION)), 'first');
    }

    /** A handle over a pipe whose reader is gone: each fwrite() to it fails with an error. */
    private static function brokenHandle(): WriteHandle
    {
        $pair = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
        self::assertIsArray($pair);
        fclose($pair[1]);

        return new WriteHandle(new WritePipe($pair[0], 65536, new OwnProcess(OwnProcess::WRITE_SESSION)), 'first');
    }

    /** The blank lines sent when a line may take 64 KiB. */
    private static function blank(): string
    {
        return str_repeat(' ', 65536)."\n".str_repeat(' ', 8192)."\n";
    }

    /** @return array{string, \Throwable|null} the message and the previous exception of the ClosedException that `$use` throws */
    private static function closed(\Closure $use): array
    {
        try {
            $use();
        } catch (ClosedException $e) {
            return [$e->getMessage(), $e->getPrevious()];
        }
        self::fail('no ClosedException');
    }
}
