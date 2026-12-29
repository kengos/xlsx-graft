<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\LineOrigin;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteStop;

/** Which call of `build` the diagnostics of a result say the engine stopped at. */
final class WriteStopTest extends TestCase
{
    use SameValue;

    /** @var list<int> the lines asked for */
    private array $asked = [];

    public function testTheStopIsTheCallThatWroteTheLineOfAnErrorThatFollowsAWarning(): void
    {
        $diagnostics = [self::diagnostic('warn', ['line' => 2]), self::diagnostic('error', ['line' => 4])];

        self::assertSameValue(new WriteOutputStop(6, null), WriteStop::of($diagnostics, $this->originAt(6)));
        self::assertSame([4], $this->asked);
    }

    public function testTheFirstOfTwoErrorsIsTheOneThatCounts(): void
    {
        $diagnostics = [self::diagnostic('error', ['line' => 4]), self::diagnostic('error', ['line' => 5])];

        self::assertSameValue(new WriteOutputStop(0, null), WriteStop::of($diagnostics, $this->originAt(0)));
        self::assertSame([4], $this->asked);
    }

    public function testThereIsNoStopWithoutAnError(): void
    {
        self::assertNull(WriteStop::of([], $this->originAt(0)));
        self::assertNull(WriteStop::of([self::diagnostic('warn', ['line' => 2]), self::diagnostic('notice', ['line' => 3])], $this->originAt(0)));
        self::assertSame([], $this->asked);
    }

    public function testThereIsNoStopWhenTheFirstErrorHasNoLine(): void
    {
        $diagnostics = [self::diagnostic('error', []), self::diagnostic('error', ['line' => 5])];

        self::assertNull(WriteStop::of($diagnostics, $this->originAt(0)));
        self::assertNull(WriteStop::of([self::diagnostic('error', ['line' => '5'])], $this->originAt(0)));
        self::assertSame([], $this->asked);
    }

    public function testThereIsNoStopForALineThatNoCallWrote(): void
    {
        self::assertNull(WriteStop::of([self::diagnostic('error', ['line' => 1])], $this->originAt(null)));
        self::assertSame([1], $this->asked);
    }

    /** @return callable(int): LineOrigin an `originAt` that answers a line the call `$call` wrote and keeps the lines asked for */
    private function originAt(?int $call): callable
    {
        return function (int $line) use ($call): LineOrigin {
            $this->asked[] = $line;

            return new LineOrigin($call, null);
        };
    }

    /** @param array<mixed> $location */
    private static function diagnostic(string $severity, array $location): Diagnostic
    {
        return new Diagnostic('c', 'm', $severity, [], $location);
    }
}
